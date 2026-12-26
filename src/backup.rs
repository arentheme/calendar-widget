use crate::config::{Account, Config, ProviderKind, Secret};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const APP: &str = "calendar-widget";
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Backup {
    app: String,
    format: u32,
    version: String,
    exported: String,
    config: Config,
}

pub fn file_name() -> String {
    format!("calendar-widget-settings-{}.json", chrono::Local::now().format("%Y-%m-%d"))
}

pub fn export(cfg: &Config) -> Vec<u8> {
    let mut config = cfg.clone();
    config.window = None;
    let backup = Backup {
        app: APP.into(),
        format: FORMAT,
        version: env!("CARGO_PKG_VERSION").into(),
        exported: chrono::Local::now().to_rfc3339(),
        config,
    };
    serde_json::to_vec_pretty(&backup).unwrap_or_default()
}

pub struct Imported {
    pub config: Config,
    pub skipped: Vec<String>,
}

fn same_account(a: &Account, b: &Account) -> bool {
    a.id == b.id
        || (a.kind == b.kind
            && match a.kind {
                ProviderKind::Google | ProviderKind::Microsoft => !a.label.is_empty() && a.label == b.label,
                _ => a.server_url.trim() == b.server_url.trim() && a.username.trim() == b.username.trim(),
            })
}

pub fn import(bytes: &[u8], current: &Config, secrets: &HashMap<String, Secret>) -> Result<Imported> {
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: serde_json::Value = serde_json::from_slice(body)?;
    let mut file: Config = if value.get("app").and_then(|v| v.as_str()) == Some(APP) {
        serde_json::from_value::<Backup>(value)?.config
    } else if value.get("accounts").is_some() {
        serde_json::from_value(value)?
    } else {
        bail!("this is not a Calendar Widget settings file");
    };

    let mut skipped = Vec::new();
    let mut accounts = current.accounts.clone();
    for acc in std::mem::take(&mut file.accounts) {
        if let Some(existing) = accounts.iter_mut().find(|a| same_account(a, &acc)) {
            for cal in &mut existing.calendars {
                if let Some(saved) = acc.calendars.iter().find(|c| c.id == cal.id) {
                    cal.enabled = saved.enabled;
                    cal.custom_color = saved.custom_color.clone();
                }
            }
        } else if acc.kind == ProviderKind::Ics || secrets.contains_key(&acc.id) {
            accounts.push(acc);
        } else {
            skipped.push(if acc.label.is_empty() { acc.kind.name().to_string() } else { acc.label.clone() });
        }
    }
    file.accounts = accounts;
    file.window = current.window;
    for (mine, theirs) in [
        (&current.google_client_id, &mut file.google_client_id),
        (&current.google_client_secret, &mut file.google_client_secret),
        (&current.microsoft_client_id, &mut file.microsoft_client_id),
    ] {
        if theirs.trim().is_empty() {
            *theirs = mine.clone();
        }
    }
    file.migrate();
    Ok(Imported { config: file, skipped })
}
