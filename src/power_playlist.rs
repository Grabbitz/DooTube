use crate::power_prefs::Connection;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Command,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use url::Url;

struct Session {
    token: String,
    client_id: String,
    expires: Instant,
}
static SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));
static GENERATION: AtomicU64 = AtomicU64::new(0);
fn session() -> &'static Mutex<Option<Session>> {
    &SESSION
}
fn random() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "Could not generate OAuth randomness.".to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
static HTTP: LazyLock<ureq::Agent> =
    LazyLock::new(|| crate::power_services::http_agent(Duration::from_secs(30)));
fn connect(cfg: &Connection) -> Result<Value, String> {
    let client = cfg.client_id.trim();
    if client.is_empty() {
        return Err("Set a Google Desktop OAuth client ID in settings first.".into());
    }
    let generation = {
        let mut current = session().lock().unwrap();
        let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        *current = None;
        generation
    };
    let verifier = random()?;
    let state = random()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "Could not start the local OAuth callback.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Could not configure the OAuth callback.")?;
    let redirect = format!(
        "http://127.0.0.1:{}/oauth/callback",
        listener
            .local_addr()
            .map_err(|_| "Could not determine the OAuth callback port.")?
            .port()
    );
    let mut auth = Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
    auth.query_pairs_mut()
        .append_pair("client_id", client)
        .append_pair("redirect_uri", &redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", "https://www.googleapis.com/auth/youtube.force-ssl")
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    let opened = Command::new("open")
        .arg(auth.as_str())
        .status()
        .map_err(|_| "Could not open the system browser.")?;
    if !opened.success() {
        return Err("Could not open the system browser.".into());
    }
    let deadline = Instant::now() + Duration::from_secs(180);
    let code = loop {
        if GENERATION.load(Ordering::SeqCst) != generation {
            return Err("Connection cancelled.".into());
        }
        if Instant::now() >= deadline {
            return Err("Google connection timed out.".into());
        }
        let (mut stream, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(_) => return Err("OAuth callback failed.".into()),
        };
        // macOS hands the listener's non-blocking mode to accepted sockets.
        if stream.set_nonblocking(false).is_err() {
            continue;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut bytes = [0u8; 8192];
        let count = match stream.read(&mut bytes) {
            Ok(n) => n,
            Err(_) => continue,
        };
        let request = String::from_utf8_lossy(&bytes[..count]);
        let mut parts = request.lines().next().unwrap_or("").split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        let parsed = Url::parse(&format!("http://127.0.0.1{target}"));
        let callback = parsed.ok().filter(|u| {
            method == "GET" && u.path() == "/oauth/callback" && u.host_str() == Some("127.0.0.1")
        });
        let Some(callback) = callback else {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        };
        let params: Vec<_> = callback.query_pairs().collect();
        let values = |key: &str| {
            params
                .iter()
                .filter(|(k, _)| k == key)
                .map(|(_, v)| v.as_ref())
                .collect::<Vec<_>>()
        };
        if values("state").as_slice() != [state.as_str()] {
            let _ = stream.write_all(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        }
        let codes = values("code");
        let body = if codes.len() == 1 {
            "Google authorization received. You may close this window."
        } else {
            "Google authorization was not completed. You may close this window."
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
        if codes.len() != 1 || codes[0].is_empty() {
            return Err("Google authorization was not completed.".into());
        }
        break codes[0].to_owned();
    };
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("code", &code)
        .append_pair("client_id", client)
        .append_pair("redirect_uri", &redirect)
        .append_pair("grant_type", "authorization_code")
        .append_pair("code_verifier", &verifier);
    if !cfg.client_secret.is_empty() {
        form.append_pair("client_secret", &cfg.client_secret);
    }
    let mut response = HTTP
        .post("https://oauth2.googleapis.com/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.finish())
        .map_err(|_| "Google token exchange failed.")?;
    if !response.status().is_success() {
        return Err(format!(
            "Google token exchange failed (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let token: Value = response
        .body_mut()
        .read_json()
        .map_err(|_| "Google returned an invalid token response.")?;
    let access = token
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or("Google returned no access token.")?;
    let lifetime = token
        .get("expires_in")
        .and_then(Value::as_u64)
        .filter(|&n| n > 30 && n <= 86400)
        .ok_or("Google returned an invalid token lifetime.")?;
    let mut current = session().lock().unwrap();
    if GENERATION.load(Ordering::SeqCst) != generation {
        return Err("Connection cancelled.".into());
    }
    *current = Some(Session {
        token: access.to_owned(),
        client_id: client.to_owned(),
        expires: Instant::now() + Duration::from_secs(lifetime - 30),
    });
    Ok(json!({"ok":true,"connected":true}))
}

pub fn request(m: &Value, cfg: &Connection) -> Result<Value, String> {
    let action = m
        .get("type")
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix("playlist:"))
        .ok_or("Unknown playlist action.")?;
    if action == "disconnect" {
        let mut current = session().lock().unwrap();
        GENERATION.fetch_add(1, Ordering::SeqCst);
        *current = None;
        return Ok(json!({"ok":true,"connected":false}));
    }
    if action == "connect" {
        return connect(cfg);
    }
    let token = {
        let mut current = session().lock().unwrap();
        if current
            .as_ref()
            .is_some_and(|s| s.expires <= Instant::now() || s.client_id != cfg.client_id.trim())
        {
            *current = None;
        }
        if action == "status" {
            return Ok(json!({"ok":true,"connected":current.is_some()}));
        }
        current
            .as_ref()
            .map(|s| s.token.clone())
            .ok_or("Connect Google before using playlist actions.")?
    };
    let data = m.get("data").unwrap_or(&Value::Null);
    let field = |name: &str| {
        data.get(name)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Missing {name}."))
    };
    let mut url = Url::parse("https://www.googleapis.com/youtube/v3/playlistItems").unwrap();
    let mut payload = Value::Null;
    match action {
        "list" => {
            url.query_pairs_mut()
                .append_pair("part", "snippet")
                .append_pair("playlistId", field("playlistId")?)
                .append_pair("maxResults", "50");
            if let Some(page) = data
                .get("pageToken")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                url.query_pairs_mut().append_pair("pageToken", page);
            }
        }
        "insert" | "reorder" => {
            url.query_pairs_mut().append_pair("part", "snippet");
            payload = json!({"snippet":{"playlistId":field("playlistId")?,"resourceId":{"kind":"youtube#video","videoId":field("videoId")?}}});
            if action == "reorder" {
                payload["id"] = json!(field("itemId")?);
                payload["snippet"]["position"] = json!(
                    data.get("position")
                        .and_then(Value::as_u64)
                        .ok_or("Invalid position.")?
                );
            }
        }
        "remove" => {
            url.query_pairs_mut().append_pair("id", field("itemId")?);
        }
        _ => return Err("Unknown playlist action.".into()),
    }
    let auth = format!("Bearer {token}");
    let http = &*HTTP;
    let response = match action {
        "list" => http.get(url.as_str()).header("Authorization", &auth).call(),
        "remove" => http
            .delete(url.as_str())
            .header("Authorization", &auth)
            .call(),
        "insert" => http
            .post(url.as_str())
            .header("Authorization", &auth)
            .send_json(&payload),
        "reorder" => http
            .put(url.as_str())
            .header("Authorization", &auth)
            .send_json(&payload),
        _ => unreachable!(),
    }
    .map_err(
        |_| "YouTube request failed. The last change may have taken effect; check before retrying.",
    )?;
    let mut response = response;
    let status = response.status();
    if !status.is_success() {
        if status.as_u16() == 401 {
            let mut current = session().lock().unwrap();
            if current.as_ref().is_some_and(|s| s.token == token) {
                *current = None;
            }
        }
        return Err(format!(
            "YouTube request failed (HTTP {}).",
            status.as_u16()
        ));
    }
    let body = if status.as_u16() == 204 {
        json!({})
    } else {
        response
            .body_mut()
            .read_json::<Value>()
            .map_err(|_| "YouTube returned an unreadable response.")?
    };
    Ok(json!({"ok":true,"data":body}))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Never connects, so no request leaves the machine.
    #[test]
    fn playlist_actions_need_a_connection_first() {
        let cfg = Connection {
            endpoint: String::new(),
            model: String::new(),
            prompt: String::new(),
            key: String::new(),
            client_id: String::new(),
            client_secret: String::new(),
        };
        let run = |kind: &str| request(&json!({"type":kind,"data":{"itemId":"x"}}), &cfg);
        assert_eq!(run("playlist:status").unwrap()["connected"], false);
        for kind in ["playlist:list", "playlist:insert", "playlist:remove"] {
            assert!(
                run(kind).unwrap_err().starts_with("Connect Google"),
                "{kind}"
            );
        }
        assert!(run("playlist:connect").unwrap_err().contains("client ID"));
        assert!(run("remove").is_err());
    }
}
