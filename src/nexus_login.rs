//! Signing in to the Nexus in the browser, instead of pasting a key: OAuth with PKCE. The site sends the
//! browser back to an address of this computer, with a code that only this program can trade for the tokens.
//! It only works for applications that the Nexus registered; the release build carries the client ID in
//! LINMODS_NEXUS_APP. Without it the window offers only the key.

use crate::nexus;
use crate::records::now;
use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as BASE64;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SERVER: &str = "https://users.nexusmods.com/oauth";
/// How long the user has to accept on the site.
const PATIENCE: Duration = Duration::from_secs(300);
/// Where the browser goes back to, at any port of this computer. It is the address that the Nexus registers.
const BACK: &str = "/callback";

/// What stays on the computer after signing in. Never log it.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Session {
    access: String,
    refresh: String,
    /// When `access` stops working.
    expires: u64,
}

struct App {
    server: String,
    id: String,
}

/// Test builds can use a server of their own ("http://127.0.0.1:1234 id").
fn app() -> Option<App> {
    if cfg!(debug_assertions)
        && let Ok(v) = std::env::var("LINMODS_NEXUS_OAUTH")
        && let Some((server, id)) = v.split_once(' ')
    {
        return Some(App { server: server.into(), id: id.into() });
    }
    option_env!("LINMODS_NEXUS_APP").filter(|s| !s.is_empty()).map(|id| App { server: SERVER.into(), id: id.into() })
}

pub fn available() -> bool {
    app().is_some()
}

pub fn signed_in() -> bool {
    available() && load().is_some()
}

fn load() -> Option<Session> {
    serde_json::from_str(&nexus::stored(nexus::SESSION)?).ok()
}

fn save(s: &Session) -> Result<String> {
    nexus::store(nexus::SESSION, &serde_json::to_string(s)?)
}

/// Opens the site's page through `open`, waits for the user to accept there, and keeps the session.
/// Returns where it is kept.
pub fn run(open: impl FnOnce(&str)) -> Result<String> {
    save(&sign_in(&app().context("no client ID")?, open)?)
}

/// The token for a request, a new one when the last is about to end.
pub fn token() -> Result<String> {
    // The refresh token only works once: two requests at the same time can't both use it.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (Some(app), Some(s)) = (app(), load()) else { bail!("{}", again()) };
    if s.expires > now() + 60 {
        return Ok(s.access);
    }
    match renew(&app, &s) {
        Ok(new) => {
            save(&new)?;
            Ok(new.access)
        }
        // Another process of the app may have been faster.
        Err(e) => load().filter(|n| n.access != s.access && n.expires > now()).map(|n| n.access).ok_or(e),
    }
}

/// The name of the user, and whether the account is premium.
pub fn account() -> Result<(String, bool)> {
    who(&token()?).context("Nexus: unknown token")
}

fn who(token: &str) -> Option<(String, bool)> {
    let v: serde_json::Value = serde_json::from_slice(&BASE64.decode(token.split('.').nth(1)?.trim_end_matches('=')).ok()?).ok()?;
    let roles = v["user"]["membership_roles"].as_array()?;
    Some((v["user"]["username"].as_str()?.into(), roles.iter().any(|r| r == "premium" || r == "lifetimepremium")))
}

pub fn again() -> String {
    tr!("the Nexus asks you to sign in again, in the Settings", "o Nexus pede que você entre de novo, nas Configurações")
}

fn random() -> Result<String> {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(BASE64.encode(b))
}

fn sign_in(app: &App, open: impl FnOnce(&str)) -> Result<Session> {
    let (verifier, state) = (random()?, random()?);
    let door = TcpListener::bind("127.0.0.1:0")?;
    door.set_nonblocking(true)?;
    let back = format!("http://127.0.0.1:{}{BACK}", door.local_addr()?.port());
    let page = ureq::get(&format!("{}/authorize", app.server)).query_pairs([
        ("response_type", "code"),
        ("client_id", &app.id),
        ("redirect_uri", &back),
        // None: the name and the kind of account come inside the token anyway.
        ("scope", ""),
        ("state", &state),
        ("code_challenge_method", "S256"),
        ("code_challenge", &BASE64.encode(Sha256::digest(&verifier))),
    ]);
    open(page.request_url()?.as_url().as_str());
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        let Ok((mut s, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // Browsers also ask for an icon, and other programs can knock: only the answer with our state counts.
        let Some(answer) = asked(&mut s).and_then(|path| answer(&path, &state)) else {
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        };
        let text = match answer {
            Ok(_) => tr!("You can close this page and go back to linmods.", "Pode fechar esta página e voltar ao linmods."),
            Err(_) => tr!("linmods wasn't signed in. You can close this page.", "O linmods não foi conectado. Pode fechar esta página."),
        };
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        drop(s);
        let code = answer.map_err(|e| anyhow!("Nexus: {e}"))?;
        return ask(app, &[("grant_type", "authorization_code"), ("client_id", &app.id), ("redirect_uri", &back), ("code", &code), ("code_verifier", &verifier)], "");
    }
    bail!("{}", tr!("nobody accepted on the site; try again", "ninguém aceitou no site; tente de novo"))
}

/// The path that a browser asks for.
fn asked(s: &mut TcpStream) -> Option<String> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let (mut all, mut some) = (Vec::new(), [0u8; 2048]);
    while !all.windows(4).any(|w| w == b"\r\n\r\n") && all.len() < 32 * 1024 {
        let n = s.read(&mut some).ok().filter(|n| *n > 0)?;
        all.extend(&some[..n]);
    }
    let text = String::from_utf8_lossy(&all);
    text.strip_prefix("GET ")?.split(' ').next().filter(|p| p.starts_with('/')).map(String::from)
}

/// The code, or what the site says went wrong. `None`: not an answer to this sign-in.
fn answer(path: &str, state: &str) -> Option<std::result::Result<String, String>> {
    let url = ureq::get(&format!("http://127.0.0.1{path}")).request_url().ok().filter(|u| u.path() == BACK)?;
    let pairs = url.query_pairs();
    let get = |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
    if get("state")? != state {
        return None;
    }
    get("code").map(Ok).or_else(|| Some(Err(get("error_description").or_else(|| get("error"))?)))
}

fn renew(app: &App, s: &Session) -> Result<Session> {
    ask(app, &[("grant_type", "refresh_token"), ("client_id", &app.id), ("refresh_token", &s.refresh)], &s.refresh)
}

/// Asks for tokens. `refresh` is the token that goes on being used when no other one comes.
fn ask(app: &App, form: &[(&str, &str)], refresh: &str) -> Result<Session> {
    let r = nexus::named(crate::fetch::agent().post(&format!("{}/token", app.server))).send_form(form);
    let v: serde_json::Value = match r {
        Ok(r) => r.into_json()?,
        Err(ureq::Error::Status(n, r)) => {
            let v: serde_json::Value = r.into_json().unwrap_or_default();
            match v["error"].as_str() {
                // Refused when renewing: the user took the app out of the account.
                _ if !refresh.is_empty() && (400..429).contains(&n) => bail!("{}", again()),
                e => bail!("Nexus ({n}): {}", e.unwrap_or("?")),
            }
        }
        Err(e) => return Err(anyhow!(e.to_string()).context(tr!("couldn't reach the Nexus", "falha ao falar com o Nexus"))),
    };
    let access = v["access_token"].as_str().context("Nexus: no token")?.to_string();
    Ok(Session { access, refresh: v["refresh_token"].as_str().unwrap_or(refresh).into(), expires: now() + v["expires_in"].as_u64().unwrap_or(3600) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that answers each request with the next of these, and gives back the bodies.
    fn server(answers: Vec<(u16, &'static str)>) -> (App, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let app = App { server: format!("http://{}", l.local_addr().unwrap()), id: "lin mods".into() };
        let t = std::thread::spawn(move || {
            let mut bodies = Vec::new();
            for (n, a) in answers {
                let mut s = l.accept().unwrap().0;
                let mut got = String::new();
                let mut b = [0u8; 4096];
                while !got.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                    let len = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|n| n.parse::<usize>().unwrap()));
                    body.len() >= len.unwrap()
                }) {
                    let n = s.read(&mut b).unwrap();
                    got += std::str::from_utf8(&b[..n]).unwrap();
                }
                assert!(got.starts_with("POST /token ") && got.contains("Application-Name: linmods"), "{got}");
                bodies.push(got.split_once("\r\n\r\n").unwrap().1.to_string());
                write!(s, "HTTP/1.1 {n} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len()).unwrap();
            }
            bodies
        });
        (app, t)
    }

    fn pairs(query: &str) -> std::collections::BTreeMap<String, String> {
        let u = ureq::get(&format!("http://x/?{query}")).request_url().unwrap();
        u.query_pairs().into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// What a browser gets from the app's own address.
    fn knock(back: &str, path: &str) -> String {
        let mut s = TcpStream::connect(back.strip_prefix("http://").unwrap().split('/').next().unwrap()).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut text = String::new();
        let _ = s.read_to_string(&mut text);
        text
    }

    #[test]
    fn the_code_of_the_browser_becomes_a_session() {
        let (app, t) = server(vec![(200, r#"{"access_token":"a","refresh_token":"r","expires_in":100}"#)]);
        let (tx, rx) = std::sync::mpsc::channel();
        let browser = std::thread::spawn(move || {
            let page: String = rx.recv().unwrap();
            let q = pairs(page.split_once("/authorize?").unwrap().1);
            let back = q["redirect_uri"].clone();
            assert!(knock(&back, "/favicon.ico").starts_with("HTTP/1.1 404"));
            assert!(knock(&back, "/callback?code=evil&state=other").starts_with("HTTP/1.1 404"), "another program's");
            assert!(knock(&back, &format!("/callback?code=c%2B1&state={}", q["state"])).starts_with("HTTP/1.1 200"));
            q
        });
        let s = sign_in(&app, |u| tx.send(u.to_string()).unwrap()).unwrap();
        let (q, sent) = (browser.join().unwrap(), pairs(&t.join().unwrap()[0]));
        assert_eq!((s.access.as_str(), s.refresh.as_str()), ("a", "r"));
        assert!(s.expires > now() + 90 && s.expires <= now() + 100);
        assert_eq!((q["client_id"].as_str(), q["code_challenge_method"].as_str(), q["response_type"].as_str()), ("lin mods", "S256", "code"));
        assert_eq!((&sent["redirect_uri"], sent["code"].as_str()), (&q["redirect_uri"], "c+1"));
        assert_eq!(q["code_challenge"], BASE64.encode(Sha256::digest(&sent["code_verifier"])));
        assert!(sent["code_verifier"].len() == 43 && !sent.contains_key("client_secret"));
    }

    #[test]
    fn refusing_on_the_site_says_so() {
        let app = App { server: "http://127.0.0.1:9".into(), id: "x".into() };
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let t = std::thread::spawn(move || {
            let q = pairs(rx.recv().unwrap().split_once('?').unwrap().1);
            knock(&q["redirect_uri"], &format!("/callback?error=access_denied&state={}", q["state"]))
        });
        let e = sign_in(&app, |u| tx.send(u.to_string()).unwrap()).err().unwrap();
        assert_eq!(e.to_string(), "Nexus: access_denied");
        assert!(t.join().unwrap().starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn a_session_is_renewed() {
        let (app, t) = server(vec![(200, r#"{"access_token":"b","refresh_token":"r2","expires_in":9}"#), (200, r#"{"access_token":"c"}"#), (400, r#"{"error":"invalid_grant"}"#)]);
        let old = Session { access: "a".into(), refresh: "r1".into(), expires: 0 };
        let new = renew(&app, &old).unwrap();
        assert_eq!((new.access.as_str(), new.refresh.as_str()), ("b", "r2"));
        assert_eq!(renew(&app, &new).unwrap().refresh, "r2", "no other one came");
        assert_eq!(renew(&app, &old).err().unwrap().to_string(), again());
        assert_eq!(pairs(&t.join().unwrap()[0])["refresh_token"], "r1");
    }

    #[test]
    fn the_account_is_in_the_token() {
        let of = |roles: &str| who(&format!("h.{}.s", BASE64.encode(format!(r#"{{"user":{{"username":"Ann","membership_roles":[{roles}]}}}}"#))));
        assert_eq!(of(r#""member""#), Some(("Ann".into(), false)));
        assert_eq!(of(r#""member","premium""#), Some(("Ann".into(), true)));
        assert_eq!((who("x"), who("a.b.c")), (None, None));
    }
}
