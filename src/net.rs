use anyhow::{anyhow, Result};
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

const MAX_BODY: u64 = 64 * 1024 * 1024;

pub fn agent(follow_redirects: bool) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("CalendarWidget/", env!("CARGO_PKG_VERSION")));
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(Arc::new(tls));
    }
    if !follow_redirects {
        builder = builder.redirects(0);
    }
    builder.build()
}

pub fn read_body(resp: ureq::Response) -> Result<String> {
    let mut bytes = Vec::new();
    resp.into_reader().take(MAX_BODY).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn error(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, resp) => status_error(code, resp),
        ureq::Error::Transport(t) => anyhow!("Network error: {t}"),
    }
}

pub fn status_error(code: u16, resp: ureq::Response) -> anyhow::Error {
    let body = read_body(resp).unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("error_description"))
                .or_else(|| v.get("error"))
                .and_then(|m| m.as_str().map(str::to_owned))
        })
        .unwrap_or_default();
    let hint = match code {
        401 => "authentication failed",
        403 => "access denied",
        404 => "not found",
        _ => "",
    };
    let mut msg = format!("HTTP {code}");
    for part in [hint, detail.as_str()] {
        if !part.is_empty() {
            msg.push_str(" – ");
            msg.push_str(part);
        }
    }
    anyhow!(msg)
}

pub fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
