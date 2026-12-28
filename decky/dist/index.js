// The half of the plugin that is in Steam's menu. Written by hand, without a build: Decky and Steam already have React
// and the controls.

const { createElement: h, useCallback, useEffect, useState } = window.SP_REACT;
const { PanelSection, PanelSectionRow, DropdownItem, ToggleField, ButtonItem, Router, staticClasses } = window.DFL;
const api = window.__DECKY_SECRET_INTERNALS_DO_NOT_USE_OR_YOU_WILL_BE_FIRED_deckyLoaderAPIInit.connect(1, "linmods");
const [games, game, use, turn] = ["games", "game", "use", "turn"].map((name) => api.callable(name));

const TEXTS = {
  en: {
    game: "Game",
    profile: "Profile",
    mods: "Mods",
    loading: "Loading…",
    again: "Try again",
    missing: "linmods isn't installed. Open it once in Desktop Mode, so that it shows up in the applications menu.",
    noGames: "No game that can have mods was found.",
    noMods: "This game has no mods.",
    running: "The game is running: changes are for the next time it starts.",
  },
  pt: {
    game: "Jogo",
    profile: "Perfil",
    mods: "Mods",
    loading: "Carregando…",
    again: "Tentar de novo",
    missing: "O linmods não está instalado. Abra ele uma vez no Modo Desktop, para ele aparecer no menu de aplicativos.",
    noGames: "Nenhum jogo que aceite mods foi encontrado.",
    noMods: "Este jogo não tem mods.",
    running: "O jogo está aberto: as mudanças valem para a próxima vez que ele abrir.",
  },
  es: {
    game: "Juego",
    profile: "Perfil",
    mods: "Mods",
    loading: "Cargando…",
    again: "Reintentar",
    missing: "linmods no está instalado. Ábrelo una vez en el Modo Escritorio, para que aparezca en el menú de aplicaciones.",
    noGames: "No se encontró ningún juego que acepte mods.",
    noMods: "Este juego no tiene mods.",
    running: "El juego está abierto: los cambios son para la próxima vez que se abra.",
  },
  fr: {
    game: "Jeu",
    profile: "Profil",
    mods: "Mods",
    loading: "Chargement…",
    again: "Réessayer",
    missing: "linmods n'est pas installé. Ouvrez-le une fois en mode Bureau, pour qu'il apparaisse dans le menu des applications.",
    noGames: "Aucun jeu qui accepte des mods n'a été trouvé.",
    noMods: "Ce jeu n'a pas de mods.",
    running: "Le jeu est ouvert : les changements valent pour sa prochaine ouverture.",
  },
  de: {
    game: "Spiel",
    profile: "Profil",
    mods: "Mods",
    loading: "Wird geladen…",
    again: "Erneut versuchen",
    missing: "linmods ist nicht installiert. Öffne es einmal im Desktop-Modus, damit es im Anwendungsmenü erscheint.",
    noGames: "Kein Spiel gefunden, das Mods annimmt.",
    noMods: "Dieses Spiel hat keine Mods.",
    running: "Das Spiel ist offen: Änderungen gelten beim nächsten Start.",
  },
};
const language = window.LocalizationManager?.m_rgLocalesToUse?.[0] ?? navigator.language ?? "en";
const T = TEXTS[language.slice(0, 2)] ?? TEXTS.en;

const row = (...inside) => h(PanelSectionRow, null, ...inside);
const text = (said) => row(h("div", { style: { fontSize: "13px", overflowWrap: "anywhere" } }, said));

// The game chosen in the menu, kept while Steam is open: the menu is made again each time it opens.
let chosen;

function Content() {
  const running = Number(Router?.MainRunningApp?.appid) || undefined;
  const [all, setAll] = useState();
  const [appid, setAppid] = useState();
  const [now, setNow] = useState();
  const [error, setError] = useState();
  const [busy, setBusy] = useState(false);

  // What the app answers, or `undefined` when it says why not.
  const say = useCallback(async (answer) => {
    try {
      const said = await answer;
      setError(said.error);
      return said.error ? undefined : said;
    } catch (e) {
      setError(String(e?.message ?? e));
    }
  }, []);

  const start = useCallback(async () => {
    const list = (await say(games()))?.list;
    if (!list) return;
    list.sort((a, b) => a.name.localeCompare(b.name));
    const there = (id) => list.some((g) => g.appid === id);
    setAll(list);
    setAppid([running, chosen, list[0]?.appid].find(there));
  }, []);

  useEffect(() => void start(), []);
  useEffect(() => {
    if (appid === undefined) return;
    let here = true;
    setNow(undefined);
    say(game(appid)).then((said) => here && setNow(said));
    return () => {
      here = false;
    };
  }, [appid]);

  // One change at a time. The lists are read again after it: a mod may turn others on or off.
  const change = async (answer) => {
    setBusy(true);
    await say(answer);
    const said = await game(appid).catch(() => undefined);
    if (said && !said.error) setNow(said);
    setBusy(false);
  };

  const parts = [];
  if (error) {
    parts.push(text(error === "missing" ? T.missing : error));
    if (!all || !now) parts.push(row(h(ButtonItem, { layout: "below", onClick: () => (all ? say(game(appid)).then(setNow) : start()) }, T.again)));
  } else if (!all) {
    parts.push(text(T.loading));
  }
  if (all && !all.length) parts.push(text(T.noGames));
  if (all?.length) {
    parts.push(
      row(
        h(DropdownItem, {
          label: T.game,
          rgOptions: all.map((g) => ({ data: g.appid, label: g.name })),
          selectedOption: appid,
          disabled: busy,
          onChange: (o) => setAppid((chosen = o.data)),
        }),
      ),
    );
  }
  if (now) {
    parts.push(
      row(
        h(DropdownItem, {
          label: T.profile,
          rgOptions: now.profiles.map((p) => ({ data: p.name, label: p.name })),
          selectedOption: now.profiles.find((p) => p.in_use)?.name,
          disabled: busy,
          onChange: (o) => change(use(appid, o.data)),
        }),
      ),
    );
    if (running === appid) parts.push(text(T.running));
  } else if (all?.length && !error) {
    parts.push(text(T.loading));
  }
  const mods = now?.mods.map((m) =>
    h(PanelSectionRow, { key: m.id }, h(ToggleField, { label: m.name, description: m.version ?? undefined, checked: m.on, disabled: busy, onChange: (on) => change(turn(appid, m.id, on)) })),
  );
  return h(
    "div",
    null,
    h(PanelSection, null, ...parts),
    mods && h(PanelSection, { title: T.mods }, ...(mods.length ? mods : [text(T.noMods)])),
  );
}

// The three lines of a list, one of them off.
const icon = h(
  "svg",
  { viewBox: "0 0 24 24", width: "1em", height: "1em", fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round" },
  h("path", { d: "M4 6h16M4 12h16M4 18h9" }),
);

export default () => ({
  name: "linmods",
  titleView: h("div", { className: staticClasses.Title }, "linmods"),
  content: h(Content),
  icon,
});
