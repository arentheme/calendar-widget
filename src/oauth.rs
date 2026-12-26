use crate::config::{ClientCreds, Secret};
use crate::{net, platform};
use anyhow::{anyhow, bail, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct OAuthSpec {
    pub auth_url: &'static str,
    pub token_url: &'static str,
    pub scopes: &'static str,
    pub redirect_host: &'static str,
    pub extra_params: &'static [(&'static str, &'static str)],
}

pub const GOOGLE: OAuthSpec = OAuthSpec {
    auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
    token_url: "https://oauth2.googleapis.com/token",
    scopes: "https://www.googleapis.com/auth/calendar.readonly https://www.googleapis.com/auth/calendar.events",
    redirect_host: "127.0.0.1",
    extra_params: &[("access_type", "offline"), ("prompt", "consent")],
};

pub const MICROSOFT: OAuthSpec = OAuthSpec {
    auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
    token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
    scopes: "offline_access https://graph.microsoft.com/Calendars.ReadWrite https://graph.microsoft.com/User.Read",
    redirect_host: "localhost",
    extra_params: &[("prompt", "select_account")],
};

pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    pub expires_at: i64,
}

impl Tokens {
    pub fn into_secret(self) -> Secret {
        Secret {
            refresh_token: self.refresh,
            access_token: Some(self.access),
            expires_at: self.expires_at,
            password: None,
        }
    }
}

fn random_b64(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    let _ = getrandom::getrandom(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn authorize(
    spec: &OAuthSpec,
    creds: &ClientCreds,
    cancel: &AtomicBool,
    done_page: &str,
) -> Result<Tokens> {
    if creds.id.is_empty() {
        bail!("Missing OAuth client ID");
    }
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://{}:{port}", spec.redirect_host);

    let verifier = random_b64(64);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_b64(16);

    let mut url = url::Url::parse(spec.auth_url)?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", &creds.id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("scope", spec.scopes)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state);
        for (k, v) in spec.extra_params {
            q.append_pair(k, v);
        }
    }
    platform::open_url(url.as_str());

    let deadline = Instant::now() + Duration::from_secs(300);
    let code = loop {
        if cancel.load(Ordering::Relaxed) {
            bail!("Cancelled");
        }
        if Instant::now() > deadline {
            bail!("Timed out waiting for the browser sign-in");
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(result) = handle_redirect(stream, &state, done_page) {
                    break result?;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.into()),
        }
    };

    let agent = net::agent(true);
    let mut form = vec![
        ("client_id", creds.id.as_str()),
        ("code", code.as_str()),
        ("code_verifier", verifier.as_str()),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri.as_str()),
    ];
    if !creds.secret.is_empty() {
        form.push(("client_secret", creds.secret.as_str()));
    }
    token_request(&agent, spec, &form)
}

pub fn refresh(agent: &ureq::Agent, spec: &OAuthSpec, creds: &ClientCreds, refresh_token: &str) -> Result<Tokens> {
    let mut form = vec![
        ("client_id", creds.id.as_str()),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if !creds.secret.is_empty() {
        form.push(("client_secret", creds.secret.as_str()));
    }
    if spec.token_url == MICROSOFT.token_url {
        form.push(("scope", MICROSOFT.scopes));
    }
    token_request(agent, spec, &form)
}

fn token_request(agent: &ureq::Agent, spec: &OAuthSpec, form: &[(&str, &str)]) -> Result<Tokens> {
    let resp = agent.post(spec.token_url).send_form(form).map_err(net::error)?;
    let v: Value = resp.into_json()?;
    let access = v["access_token"]
        .as_str()
        .ok_or_else(|| anyhow!("Token response without access_token"))?
        .to_string();
    let expires_in = v["expires_in"].as_i64().unwrap_or(3600);
    Ok(Tokens {
        access,
        refresh: v["refresh_token"].as_str().map(str::to_owned),
        expires_at: chrono::Utc::now().timestamp() + expires_in,
    })
}

fn handle_redirect(mut stream: TcpStream, state: &str, done_page: &str) -> Option<Result<String>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16 * 1024 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let request = String::from_utf8_lossy(&buf);
    let target = request.lines().next()?.split_whitespace().nth(1)?.to_string();
    let Some((_, query)) = target.split_once('?') else {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return None;
    };

    let mut code = None;
    let mut got_state = None;
    let mut error = None;
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => got_state = Some(v.into_owned()),
            "error_description" => error = Some(v.into_owned()),
            "error" if error.is_none() => error = Some(v.into_owned()),
            _ => {}
        }
    }

    let (result, message) = match (code, error) {
        (_, Some(err)) => (Err(anyhow!("Sign-in failed: {err}")), err),
        (Some(c), None) if got_state.as_deref() == Some(state) => (Ok(c), done_page.to_string()),
        (Some(_), None) => (Err(anyhow!("Sign-in failed: state mismatch")), "State mismatch".into()),
        (None, None) => return None,
    };
    let html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Calendar Widget</title></head>\
         <body style=\"font-family:'Segoe UI',sans-serif;background:#202020;color:#fff;display:flex;\
         align-items:center;justify-content:center;height:100vh;margin:0\"><p style=\"font-size:18px\">{}</p>\
         </body></html>",
        html_escape(&message)
    );
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    Some(result)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub struct Session<'a> {
    pub agent: &'a ureq::Agent,
    pub spec: &'static OAuthSpec,
    pub creds: &'a ClientCreds,
    pub secret: &'a mut Secret,
}

impl Session<'_> {
    fn token(&mut self, force_refresh: bool) -> Result<String> {
        let now = chrono::Utc::now().timestamp();
        if !force_refresh && self.secret.expires_at > now + 60 {
            if let Some(t) = &self.secret.access_token {
                return Ok(t.clone());
            }
        }
        let rt = self
            .secret
            .refresh_token
            .clone()
            .ok_or_else(|| anyhow!("Session expired – remove and add this account again"))?;
        let tokens = refresh(self.agent, self.spec, self.creds, &rt)?;
        self.secret.access_token = Some(tokens.access.clone());
        self.secret.expires_at = tokens.expires_at;
        if tokens.refresh.is_some() {
            self.secret.refresh_token = tokens.refresh;
        }
        Ok(tokens.access)
    }

    pub fn get_json(&mut self, url: &str, headers: &[(&str, &str)]) -> Result<Value> {
        self.request("GET", url, headers, None)
    }

    pub fn send_json(&mut self, method: &str, url: &str, body: &Value) -> Result<Value> {
        self.request(method, url, &[], Some(body))
    }

    pub fn delete(&mut self, url: &str) -> Result<()> {
        match self.request("DELETE", url, &[], None) {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().starts_with("HTTP 404") || e.to_string().starts_with("HTTP 410") => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn request(&mut self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<Value> {
        for attempt in 0..2 {
            let token = self.token(attempt > 0)?;
            let mut req = self.agent.request(method, url).set("Authorization", &format!("Bearer {token}"));
            for (k, v) in headers {
                req = req.set(k, v);
            }
            let result = match body {
                Some(b) => req.send_json(b),
                None => req.call(),
            };
            match result {
                Ok(resp) => {
                    let text = net::read_body(resp)?;
                    return Ok(if text.trim().is_empty() { Value::Null } else { serde_json::from_str(&text)? });
                }
                Err(ureq::Error::Status(401, _)) if attempt == 0 => continue,
                Err(ureq::Error::Status(403, resp)) => {
                    let e = net::status_error(403, resp);
                    bail!("{e} – if this account was added before, remove and add it again to grant write access")
                }
                Err(e) => return Err(net::error(e)),
            }
        }
        bail!("Unauthorized")
    }
}
