//! The "Tools" tab: programs that run in the game's Windows.

use super::browse_tab::{self, Pending};
use super::{AppWindow, StartItem, State, ToolItem, log, set_msg};
use crate::games::Game;
use crate::{reshade, start, tools};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;

/// The programs that are open: game and file.
static OPEN: Mutex<Vec<(u32, PathBuf)>> = Mutex::new(Vec::new());

fn open() -> std::sync::MutexGuard<'static, Vec<(u32, PathBuf)>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The programs being downloaded, and for which game.
static GETTING: Mutex<Vec<(u32, &'static str)>> = Mutex::new(Vec::new());

fn getting() -> std::sync::MutexGuard<'static, Vec<(u32, &'static str)>> {
    GETTING.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// The launch option being made for a game, while it isn't the one that Steam has.
    static DRAFT: RefCell<Option<(u32, String)>> = const { RefCell::new(None) };
}

/// The section "When the game starts".
fn refresh_start(ui: &AppWindow, g: &Game) {
    ui.set_tried(crate::worked::tried(g).unwrap_or_default().into());
    let now = start::line(g);
    let line = DRAFT.with(|d| {
        let mut d = d.borrow_mut();
        if d.as_ref().is_some_and(|(a, l)| *a != g.steam.appid || *l == now) {
            *d = None;
        }
        d.as_ref().map(|d| d.1.clone())
    });
    ui.set_start_changed(line.is_some());
    let line = line.unwrap_or(now);
    let items = start::extras(g, &line).into_iter().map(|e| StartItem { key: e.key.into(), name: e.name.into(), what: e.what.into(), there: e.there, on: e.on });
    ui.set_start_items(ModelRc::new(VecModel::from(items.collect::<Vec<_>>())));
    ui.set_start_line(line.into());
    ui.set_game_updates(g.steam.waits_to_update().map_or(-1, i32::from));
    ui.set_proton_log(if !g.steam.uses_proton() || g.steam.other.is_some() { 0 } else if start::log_of(g).is_file() { 2 } else { 1 });
}

fn toggle_start(ui: &AppWindow, g: &Game, key: &str, on: bool) {
    let line = start::with(g, &ui.get_start_line(), key, on);
    let done = line.and_then(|line| {
        if start::ours(g) {
            return start::save(g, &line);
        }
        DRAFT.with(|d| *d.borrow_mut() = Some((g.steam.appid, line)));
        Ok(())
    });
    if let Err(e) = done {
        set_msg(ui, format!("{e:#}"), true);
    }
    refresh_start(ui, g);
}

/// Starts the game with Proton's log on, and shows it when the game closes.
fn play_with_log(ui: &AppWindow, g: Game) {
    let weak = ui.as_weak();
    set_msg(ui, tr!("The log opens when the game closes.", "O log abre quando o jogo fechar."), false);
    std::thread::spawn(move || match start::with_log(&g) {
        Ok(f) => {
            super::open(&f.to_string_lossy());
            done(weak, g.steam.appid, Ok(String::new()));
        }
        Err(e) => done(weak, g.steam.appid, Err(e)),
    });
}

/// Downloads one of the programs the app offers.
fn get(ui: &AppWindow, g: &Game, name: &str) {
    let program = tools::offers(g).into_iter().find(|o| o.name == name);
    let effects = reshade::offers(g).into_iter().find(|o| o.name == name);
    if let Some((domain, mod_id)) = program.as_ref().and_then(tools::page) {
        let want = super::nexus_get::Want { domain: domain.into(), mod_id, name: name.into(), have: None, with_needs: false };
        return super::nexus_get::one(ui, g.clone(), want);
    }
    let Some(name) = program.as_ref().map(|o| o.name).or(effects.map(|o| o.name)) else { return };
    let at = (g.steam.appid, name);
    if getting().contains(&at) {
        return;
    }
    getting().push(at);
    refresh(ui, g);
    let (weak, g) = (ui.as_weak(), g.clone());
    std::thread::spawn(move || {
        let mut last = u64::MAX;
        let mut progress = |n: u64, total: u64| {
            let percent = (n * 100).checked_div(total).unwrap_or(0);
            if std::mem::replace(&mut last, percent) != percent {
                let txt = tr!("Downloading {}… {percent}%", "Baixando {}… {percent}%", name);
                let _ = weak.upgrade_in_event_loop(move |ui| super::set_progress(&ui, txt));
            }
        };
        let r = match program {
            Some(o) => tools::get(&g, &o, &mut progress).map(|t| tr!("{} is ready to run.", "O {} está pronto para abrir.", t.name)),
            None => reshade::get(&g, name, &mut progress),
        };
        getting().retain(|x| *x != at);
        let _ = weak.upgrade_in_event_loop(|ui| super::set_progress(&ui, ""));
        done(weak, at.0, r);
    });
}

pub fn refresh(ui: &AppWindow, g: &Game) {
    ui.set_has_tools(tools::applies(g) || g.steam.other.is_none());
    if ui.get_game_tab() != 5 {
        return;
    }
    if !ui.get_has_tools() {
        return ui.set_game_tab(0);
    }
    refresh_start(ui, g);
    let mut items: Vec<ToolItem> = tools::list(g)
        .into_iter()
        .map(|t| {
            let args = tools::join(&t.args);
            ToolItem {
                running: open().iter().any(|(a, p)| *a == g.steam.appid && *p == t.path),
                missing: !t.path.is_file(),
                place: if args.is_empty() { t.place(g) } else { format!("{}  {args}", t.place(g)) }.into(),
                name: t.name.into(),
                found: t.found,
                offer: false,
            }
        })
        .collect();
    items.extend(tools::offers(g).into_iter().map(|o| ToolItem {
        running: getting().contains(&(g.steam.appid, o.name)),
        place: o.what.into(),
        name: o.name.into(),
        offer: true,
        ..Default::default()
    }));
    items.extend(reshade::offers(g).into_iter().map(|o| ToolItem {
        running: getting().contains(&(g.steam.appid, o.name)),
        place: o.what.into(),
        name: o.name.into(),
        offer: true,
        ..Default::default()
    }));
    ui.set_tools(ModelRc::new(VecModel::from(items)));
}

pub fn connect(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_open_tools(move || {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            refresh(&ui, g);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_toggle_start(move |key, on| {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            toggle_start(&ui, g, &key, on);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_toggle_game_updates(move |on| {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        if crate::shortcuts::steam_open() {
            // It keeps this in memory, and writes over the file.
            super::open(&format!("steam://gameproperties/{}", g.steam.appid));
            set_msg(&ui, tr!("Steam is open: choose it there, in Updates.", "A Steam está aberta: escolha por lá, em Atualizações."), false);
        } else if let Err(e) = start::wait_to_update(&g, on) {
            set_msg(&ui, format!("{e:#}"), true);
        }
        refresh_start(&ui, &g);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_say_worked(move |yes| {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        // The form of what doesn't work asks for it.
        if !yes && super::copy_text(&crate::diagnose::report(Some(&g))) {
            set_msg(&ui, tr!("The report is copied, to paste in the form. Look it over before you send it.", "O relatório foi copiado, para colar no formulário. Dê uma olhada antes de enviar."), false);
        }
        super::open(&crate::worked::form(&g, yes));
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_copy_start(move || {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        if !super::copy_text(&ui.get_start_line()) {
            return set_msg(&ui, tr!("Couldn't copy: install wl-clipboard or xclip.", "Não deu para copiar: instale o wl-clipboard ou o xclip."), true);
        }
        start::open_steam(&g);
        set_msg(&ui, tr!("Copied. In the window of Steam, paste it in \"Launch options\", over what is there.", "Copiado. Na janela da Steam, cole em \"Opções de inicialização\", por cima do que estiver lá."), false);
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_play_with_log(move || {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) {
            play_with_log(&ui, g);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_check_files(move || {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        ui.set_checking_files(true);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let (damage, note) = crate::health::verify(&g);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_checking_files(false);
                if ui.get_games().row_data(ui.get_current() as usize).is_none_or(|i| i.appid != g.steam.appid as i32) {
                    return;
                }
                if damage.is_empty() {
                    return set_msg(&ui, note, false);
                }
                super::problems_prompt::show_damage(&ui, &damage, note);
            });
        });
    });
    let st = state.clone();
    ui.on_open_proton_log(move || {
        if let Some(g) = st.borrow().game() {
            super::open(&start::log_of(g).to_string_lossy());
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_run_tool(move |i| {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            run(&ui, g, i as usize);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_get_tool(move |name| {
        if let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game()) {
            get(&ui, g, &name);
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_add_tool(move || {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let file = rfd::FileDialog::new()
                .set_title(tr!("Choose the program", "Escolha o programa"))
                .set_directory(g.dir())
                .add_filter(tr!("Windows programs", "Programas de Windows"), &["exe", "EXE", "bat"])
                .add_filter(tr!("All files", "Todos os arquivos"), &["*"])
                .pick_file();
            if let Some(f) = file {
                done(weak, g.steam.appid, tools::add(&g, &f, None).map(|_| String::new()));
            }
        });
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_remove_tool(move |i| {
        let (Some(ui), Some(g)) = (weak.upgrade(), st.borrow().game().cloned()) else { return };
        if let Some(t) = tools::list(&g).get(i as usize) {
            done(ui.as_weak(), g.steam.appid, tools::remove(&g, &t.path).map(|()| String::new()));
        }
    });
    let (weak, st) = (ui.as_weak(), state.clone());
    ui.on_tool_options(move |i| {
        let Some(ui) = weak.upgrade() else { return };
        let mut st = st.borrow_mut();
        let Some(t) = st.game().and_then(|g| tools::list(g).into_iter().nth(i as usize)) else { return };
        let text = tr!("What goes after the program's name when it starts. Quotes around a value with spaces.", "O que vai depois do nome do programa quando ele abre. Aspas em volta de um valor com espaços.");
        browse_tab::confirm(&ui, &mut st, &tr!("Options of {}", "Opções do {}", t.name), &text, &tr!("Save", "Salvar"), Pending::ToolOptions(t.path));
        super::profile_menu::ask_name(&ui, &tools::join(&t.args));
    });
}

pub fn set_options(ui: &AppWindow, state: &State, path: PathBuf) {
    let Some(g) = state.game() else { return };
    done(ui.as_weak(), g.steam.appid, tools::add(g, &path, Some(tools::split(&ui.get_confirm_value()))).map(|_| String::new()));
}

fn run(ui: &AppWindow, g: &Game, i: usize) {
    let Some(t) = tools::list(g).into_iter().nth(i) else { return };
    let at = (g.steam.appid, t.path.clone());
    if open().contains(&at) {
        return;
    }
    open().push(at.clone());
    refresh(ui, g);
    let (weak, g) = (ui.as_weak(), g.clone());
    std::thread::spawn(move || {
        let made = tools::run(&g, &t);
        open().retain(|o| *o != at);
        let msg = made.map(|m| match m.len() {
            0 => String::new(),
            1 => tr!("{} made 1 file. It is in the list as a mod.", "{} criou 1 arquivo. Ele está na lista como um mod.", t.name),
            n => tr!("{} made {n} files. They are in the list as a mod.", "{} criou {n} arquivos. Eles estão na lista como um mod.", t.name),
        });
        done(weak, at.0, msg);
    });
}

/// Says how it went and reads the lists again, when the game is still the open one.
fn done(weak: slint::Weak<AppWindow>, appid: u32, r: anyhow::Result<String>) {
    let (msg, err) = r.map_or_else(|e| (format!("{e:#}"), true), |m| (m, false));
    if !msg.is_empty() {
        log::line(&msg);
    }
    let _ = weak.upgrade_in_event_loop(move |ui| {
        if !msg.is_empty() {
            set_msg(&ui, msg, err);
        }
        ui.invoke_tools_changed(appid as i32);
    });
}
