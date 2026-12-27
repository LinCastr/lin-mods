//! What a person does on the Nexus with their account, from the app: endorsing a mod, and tracking it (the Nexus'
//! word for following). The app only does it when they click.

use crate::nexus;
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::sync::Mutex;

/// Domain, in lower case, and number of the page.
type Pages = BTreeSet<(String, u64)>;

#[derive(Debug, Default, Clone)]
pub struct Mine {
    pub endorsed: Pages,
    pub tracked: Pages,
}

impl Mine {
    pub fn has_endorsed(&self, domain: &str, id: u64) -> bool {
        self.endorsed.contains(&(domain.to_lowercase(), id))
    }

    pub fn tracks(&self, domain: &str, id: u64) -> bool {
        self.tracked.contains(&(domain.to_lowercase(), id))
    }

    /// The tracked ones of a game.
    pub fn of(&self, domain: &str) -> Vec<u64> {
        self.tracked.iter().filter(|(d, _)| d.eq_ignore_ascii_case(domain)).map(|(_, id)| *id).collect()
    }
}

/// What the account had when it was last asked. `None`: there is no key, or the site didn't answer.
static MINE: Mutex<Option<Mine>> = Mutex::new(None);

pub fn mine() -> Option<Mine> {
    MINE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn forget() {
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn key() -> Result<String> {
    nexus::load_key().with_context(|| tr!("save your Nexus API key in the Settings first", "salve antes a sua chave da API do Nexus nas Configurações"))
}

fn pages(v: &serde_json::Value, want: impl Fn(&serde_json::Value) -> bool) -> Pages {
    v.as_array().into_iter().flatten().filter(|m| want(m)).filter_map(|m| Some((m["domain_name"].as_str()?.to_lowercase(), m["mod_id"].as_u64()?))).collect()
}

/// Asks the site for both lists.
pub fn load() -> Result<Mine> {
    let key = key()?;
    let mine = Mine {
        endorsed: pages(&nexus::get_json("/user/endorsements.json", &key)?, |m| m["status"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("endorsed"))),
        tracked: pages(&nexus::get_json("/user/tracked_mods.json", &key)?, |_| true),
    };
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(mine.clone());
    Ok(mine)
}

fn change(edit: impl FnOnce(&mut Mine)) {
    edit(MINE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default());
}

/// Endorses a mod, or takes it back.
pub fn endorse(domain: &str, id: u64, version: &str, on: bool) -> Result<()> {
    checked(domain)?;
    let what = if on { "endorse" } else { "abstain" };
    let at = format!("/games/{domain}/mods/{id}/{what}.json");
    if let Err(e) = nexus::send("POST", &at, &key()?, &serde_json::json!({"Version": version})) {
        // The site's reasons, as codes.
        let text = e.to_string();
        if text.contains("NOT_DOWNLOADED_MOD") {
            bail!("{}", tr!("the Nexus only takes endorsements from who downloaded the mod there with this account", "o Nexus só aceita endosso de quem baixou o mod lá com esta conta"));
        }
        if text.contains("TOO_SOON_AFTER_DOWNLOAD") {
            bail!("{}", tr!("the Nexus asks to wait 15 minutes after the download", "o Nexus pede para esperar 15 minutos depois do download"));
        }
        if text.contains("IS_OWN_MOD") {
            bail!("{}", tr!("this mod is yours", "este mod é seu"));
        }
        return Err(e);
    }
    let page = (domain.to_lowercase(), id);
    change(|m| _ = if on { m.endorsed.insert(page) } else { m.endorsed.remove(&page) });
    Ok(())
}

/// Starts or stops tracking a mod.
pub fn track(domain: &str, id: u64, on: bool) -> Result<()> {
    checked(domain)?;
    let r = nexus::send(if on { "POST" } else { "DELETE" }, "/user/tracked_mods.json", &key()?, &serde_json::json!({"domain_name": domain, "mod_id": id}));
    // 422: it is tracked already.
    if let Err(e) = r
        && !(on && e.to_string().contains("(422)"))
    {
        return Err(e);
    }
    let page = (domain.to_lowercase(), id);
    change(|m| _ = if on { m.tracked.insert(page) } else { m.tracked.remove(&page) });
    Ok(())
}

/// It becomes part of an address.
fn checked(domain: &str) -> Result<()> {
    if domain.is_empty() || !domain.chars().all(|c| c.is_ascii_alphanumeric()) {
        bail!("{}", tr!("this mod isn't from the Nexus", "este mod não é do Nexus"));
    }
    Ok(())
}
