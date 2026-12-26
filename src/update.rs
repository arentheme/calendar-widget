use crate::net;
use anyhow::{anyhow, Result};

const DEFAULT_REPO: &str = "arentheme/calendar-widget";

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

pub const INTERVAL_SECS: u64 = 24 * 60 * 60;

pub fn repo() -> Option<&'static str> {
    let r = option_env!("CW_GITHUB_REPO").unwrap_or(DEFAULT_REPO).trim();
    (r.contains('/') && !r.starts_with('/') && !r.ends_with('/')).then_some(r)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub download: Option<String>,
}

pub fn check() -> Result<Option<Release>> {
    let repo = repo().ok_or_else(|| anyhow!("no repository configured"))?;
    let resp = net::agent(true)
        .get(&format!("https://api.github.com/repos/{repo}/releases/latest"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(net::error)?;
    let json: serde_json::Value = serde_json::from_str(&net::read_body(resp)?)?;
    let tag = json["tag_name"].as_str().ok_or_else(|| anyhow!("release has no tag"))?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if !is_newer(&version, CURRENT) {
        return Ok(None);
    }
    let page = json["html_url"].as_str().unwrap_or_default().to_string();
    let want = if cfg!(target_arch = "aarch64") { "calendar-widget-arm64.exe" } else { "calendar-widget.exe" };
    let download = json["assets"].as_array().and_then(|assets| {
        assets
            .iter()
            .find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(want)))
            .and_then(|a| a["browser_download_url"].as_str().map(str::to_owned))
    });
    Ok(Some(Release { version, page, download }))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    fn parse(v: &str) -> (Vec<u64>, bool) {
        let (core, pre) = match v.split_once(['-', '+']) {
            Some((c, _)) => (c, true),
            None => (v, false),
        };
        let mut nums: Vec<u64> = core.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect();
        while nums.len() < 3 {
            nums.push(0);
        }
        (nums, pre)
    }
    let (a, a_pre) = parse(candidate);
    let (b, b_pre) = parse(current);
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => b_pre && !a_pre,
    }
}
