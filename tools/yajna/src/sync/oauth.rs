//! Logging in to Google, and the credentials kept from it.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::sync::drive::{agent, reply};
use crate::vault::Res;

const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

// --- credentials --------------------------------------------------------------------------

fn credentials_path() -> PathBuf {
    if let Ok(p) = std::env::var("YAJNA_GDOC_CREDENTIALS") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| crate::user::home().join(".config"));
    base.join("yajna").join("gdoc.json")
}

/// A fresh access token from the stored refresh token.
pub(crate) fn refresh(agent: &ureq::Agent) -> Res<String> {
    let path = credentials_path();
    let text = fs::read_to_string(&path).map_err(|_| {
        format!(
            "no Google credentials at {}; run `yajna sync login --client <client_secret.json>` once",
            path.display()
        )
    })?;
    let c: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let token_uri = c["token_uri"]
        .as_str()
        .unwrap_or("https://oauth2.googleapis.com/token");
    let body = form(&[
        ("client_id", c["client_id"].as_str().unwrap_or("")),
        ("client_secret", c["client_secret"].as_str().unwrap_or("")),
        ("refresh_token", c["refresh_token"].as_str().unwrap_or("")),
        ("grant_type", "refresh_token"),
    ]);
    let v = reply(
        agent
            .post(token_uri)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(body),
        "refresh the Google token",
    )
    .map_err(|e| {
        // Google refuses a refresh token that was revoked or expired (after 7 days while
        // the OAuth app is in testing): only a new sign-in helps
        if e.contains("invalid_grant") {
            format!(
                "the Google sign-in in {} has expired or was revoked; run `yajna sync login --client <client_secret.json>` again",
                path.display()
            )
        } else {
            e
        }
    })?;
    v["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "refresh the Google token: no access_token in the reply".into())
}

fn b64url(bytes: &[u8]) -> String {
    base64(
        bytes,
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
        false,
    )
}

pub(crate) fn base64(bytes: &[u8], alphabet: &[u8], pad: bool) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(alphabet[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
        if pad {
            out.push_str(&"=".repeat(3 - chunk.len()));
        }
    }
    out
}

/// A login's PKCE verifier and state: secrets, from the system's random source, in hex.
fn login_secrets() -> Res<(String, String)> {
    Ok((crate::serve::random_hex(32)?, crate::serve::random_hex(16)?))
}

/// `yajna sync login`: the desktop OAuth flow with a loopback redirect and PKCE, for the
/// account that owns the docs (ADR-0011). Stores the refresh token outside the repo.
pub fn login(client: &Path) -> Res<i32> {
    let text = fs::read_to_string(client).map_err(|e| format!("{}: {e}", client.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", client.display()))?;
    let c = v.get("installed").or_else(|| v.get("web")).unwrap_or(&v);
    let (id, secret) = (
        c["client_id"].as_str().unwrap_or(""),
        c["client_secret"].as_str().unwrap_or(""),
    );
    if id.is_empty() {
        return Err(format!(
            "{}: no client_id; download the OAuth client (type Desktop app) from the Google Cloud console",
            client.display()
        ));
    }
    let auth_uri = c["auth_uri"]
        .as_str()
        .unwrap_or("https://accounts.google.com/o/oauth2/auth");
    let token_uri = c["token_uri"]
        .as_str()
        .unwrap_or("https://oauth2.googleapis.com/token");
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let redirect = format!(
        "http://{}",
        listener.local_addr().map_err(|e| e.to_string())?
    );
    let (verifier, state) = login_secrets()?;
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let url = format!(
        "{auth_uri}?{}",
        form(&[
            ("client_id", id),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &state),
        ])
    );
    eprintln!("Open this URL and allow access (a browser should open):\n{url}");
    crate::serve::open_url(&url);
    let (mut stream, _) = listener.accept().map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream.try_clone().map_err(|e| e.to_string())?)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let query = line
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .split_once('?')
        .map(|(_, q)| q)
        .unwrap_or("");
    let params: BTreeMap<&str, String> = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k, urldecode(v)))
        .collect();
    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nyajna: signed in; you can close this tab.\n");
    if params.get("state").map(String::as_str) != Some(state.as_str()) {
        return Err("login: the reply did not carry our state; try again".into());
    }
    let code = params.get("code").ok_or_else(|| {
        format!(
            "login: no code ({})",
            params.get("error").cloned().unwrap_or_default()
        )
    })?;
    let v = reply(
        agent()
            .post(token_uri)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(form(&[
                ("client_id", id),
                ("client_secret", secret),
                ("code", code),
                ("code_verifier", &verifier),
                ("redirect_uri", &redirect),
                ("grant_type", "authorization_code"),
            ])),
        "exchange the code",
    )?;
    let refresh = v["refresh_token"]
        .as_str()
        .ok_or("login: Google sent no refresh token")?;
    let path = credentials_path();
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let creds = json!({"client_id": id, "client_secret": secret, "refresh_token": refresh, "token_uri": token_uri});
    fs::write(&path, serde_json::to_string_pretty(&creds).unwrap()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    println!(
        "signed in; credentials in {} (keep them out of any repo)",
        path.display()
    );
    Ok(0)
}

fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(x) => {
                    out.push(x);
                    i += 2;
                }
                Err(_) => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url() {
        assert_eq!(b64url(b"hello"), "aGVsbG8");
        assert_eq!(b64url(b""), "");
        assert_eq!(b64url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn a_logins_secrets_are_random_hex() {
        let (verifier, state) = login_secrets().unwrap();
        assert_eq!((verifier.len(), state.len()), (64, 32));
        assert!((verifier.clone() + &state)
            .chars()
            .all(|c| c.is_ascii_hexdigit()));
        assert_ne!(login_secrets().unwrap(), (verifier, state));
    }
}
