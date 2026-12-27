use super::ics_edit::{self, Change};
use super::{calendar_enabled, collect_events, ics, parallel, random_id, DiscoveredCalendar, Job, SyncOutput, ICLOUD_URL};
use crate::config::ProviderKind;
use crate::model::{Event, FetchRange, Meeting, NewEvent, Scope, When};
use crate::{ical, net};
use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use url::Url;

const DAV: &str = "DAV:";
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const APPLE: &str = "http://apple.com/ns/ical/";
const CALSERVER: &str = "http://calendarserver.org/ns/";

const PROPFIND_PRINCIPAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#;

const PROPFIND_HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#;

const PROPFIND_CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/" xmlns:cs="http://calendarserver.org/ns/">
<d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><c:supported-calendar-component-set/><cs:source/></d:prop></d:propfind>"#;

fn basic_auth(job: &Job) -> String {
    let password = job.secret.password.clone().unwrap_or_default();
    format!("Basic {}", STANDARD.encode(format!("{}:{}", job.account.username, password)))
}

pub fn sync(job: &mut Job) -> Result<SyncOutput> {
    let base = match (job.account.kind, job.account.server_url.trim()) {
        (ProviderKind::ICloud, "") => ICLOUD_URL.to_string(),
        (_, url) => normalize_url(url),
    };
    let auth = basic_auth(job);
    let agent = net::agent(false);

    let found = discover(&agent, &base, &auth)?;
    let calendars: Vec<DiscoveredCalendar> = found
        .iter()
        .map(|c| DiscoveredCalendar {
            id: c.url.clone(),
            name: c.name.clone(),
            color: c.color.clone(),
            default_enabled: true,
            writable: c.feed.is_none(),
        })
        .collect();

    let enabled: Vec<&DavCalendar> = found.iter().filter(|c| calendar_enabled(&job.account, &c.url, true)).collect();
    let (account_id, range) = (job.account.id.as_str(), &job.range);
    let results = parallel(&enabled, |cal| match &cal.feed {
        Some(feed) => fetch_feed(feed, range, account_id, &cal.url),
        None => fetch_events(&agent, &auth, &cal.url, range, account_id),
    });
    let events = collect_events(results)?;

    Ok(SyncOutput { label: None, calendars, events })
}

pub fn create(job: &mut Job, ev: &NewEvent) -> Result<()> {
    let auth = basic_auth(job);
    let agent = net::agent(false);
    let uid = format!("{}@calendar-widget", random_id());
    let ics = build_ics(&uid, ev);
    let base = if ev.calendar_id.ends_with('/') { ev.calendar_id.clone() } else { format!("{}/", ev.calendar_id) };
    let url = Url::parse(&base)?.join(&format!("{}.ics", random_id()))?;
    let result = agent
        .put(url.as_str())
        .set("Authorization", &auth)
        .set("Content-Type", "text/calendar; charset=utf-8")
        .set("If-None-Match", "*")
        .send_string(&ics);
    match result {
        Ok(_) => Ok(()),
        Err(ureq::Error::Status(401, _)) => bail!("Authentication failed – check the username and (app) password"),
        Err(e) => Err(net::error(e)),
    }
}

pub fn update(job: &mut Job, source: &str, ev: &NewEvent, original: &Event, scope: Scope) -> Result<()> {
    let change = match (original.recurring, scope, original.recurrence_id.as_deref()) {
        (false, _, _) => Change::Single,
        (true, Scope::One, Some(rid)) => Change::Occurrence(rid),
        (true, Scope::All, _) => Change::Series { old: &original.when },
        (true, Scope::One, None) => bail!("This occurrence cannot be changed on its own"),
    };
    rewrite(job, source, |ics| ics_edit::edit(ics, ev, change))
}

pub fn delete(job: &mut Job, source: &str, original: &Event, scope: Scope) -> Result<()> {
    if original.recurring && scope == Scope::One {
        let rid = original.recurrence_id.as_deref().ok_or_else(|| anyhow!("This occurrence cannot be deleted on its own"))?;
        return rewrite(job, source, |ics| ics_edit::delete_occurrence(ics, rid));
    }
    let auth = basic_auth(job);
    let agent = net::agent(false);
    match agent.delete(source).set("Authorization", &auth).call() {
        Ok(_) | Err(ureq::Error::Status(404 | 410, _)) => Ok(()),
        Err(e) => Err(http_error(e)),
    }
}

fn rewrite(job: &mut Job, source: &str, change: impl FnOnce(&str) -> Result<String>) -> Result<()> {
    let auth = basic_auth(job);
    let agent = net::agent(false);
    let resp = agent.get(source).set("Authorization", &auth).call().map_err(http_error)?;
    let etag = resp.header("ETag").map(str::to_owned);
    let current = net::read_body(resp)?;
    let ics = change(&current)?;
    let mut req = agent.put(source).set("Authorization", &auth).set("Content-Type", "text/calendar; charset=utf-8");
    if let Some(tag) = &etag {
        req = req.set("If-Match", tag);
    }
    req.send_string(&ics).map(|_| ()).map_err(http_error)
}

fn http_error(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(401, _) => anyhow!("Authentication failed – check the username and (app) password"),
        ureq::Error::Status(403, _) => anyhow!("The server does not allow changing this event"),
        ureq::Error::Status(404 | 410, _) => anyhow!("The event no longer exists on the server"),
        ureq::Error::Status(412, _) => anyhow!("The event was changed elsewhere – refresh and try again"),
        e => net::error(e),
    }
}

fn build_ics(uid: &str, ev: &NewEvent) -> String {
    let (location, description) = ev.location_and_description();
    let utc = |t: &chrono::DateTime<chrono::Utc>| t.format("%Y%m%dT%H%M%SZ").to_string();
    let zone = match (&ev.when, ev.repeat.rrule()) {
        (When::Timed { .. }, Some(_)) => crate::platform::iana_time_zone()
            .and_then(|n| n.parse::<chrono_tz::Tz>().ok().map(|tz| (tz, n))),
        _ => None,
    };
    let mut lines = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into(), "PRODID:-//Calendar Widget//EN".into()];
    if let (Some((tz, id)), When::Timed { start, .. }) = (&zone, &ev.when) {
        use chrono::Datelike;
        lines.extend(ics_edit::vtimezone(*tz, id, start.year()));
    }
    lines.push("BEGIN:VEVENT".into());
    lines.push(format!("UID:{uid}"));
    lines.push(format!("DTSTAMP:{}", utc(&chrono::Utc::now())));
    match (&ev.when, &zone) {
        (When::AllDay { start, end }, _) => {
            lines.push(format!("DTSTART;VALUE=DATE:{}", start.format("%Y%m%d")));
            lines.push(format!("DTEND;VALUE=DATE:{}", end.format("%Y%m%d")));
        }
        (When::Timed { start, end }, Some((tz, id))) => {
            let f = |t: &chrono::DateTime<chrono::Utc>| t.with_timezone(tz).naive_local().format("%Y%m%dT%H%M%S").to_string();
            lines.push(format!("DTSTART;TZID={id}:{}", f(start)));
            lines.push(format!("DTEND;TZID={id}:{}", f(end)));
        }
        (When::Timed { start, end }, None) => {
            lines.push(format!("DTSTART:{}", utc(start)));
            lines.push(format!("DTEND:{}", utc(end)));
        }
    }
    if let Some(rule) = ev.repeat.rrule() {
        lines.push(format!("RRULE:{rule}"));
    }
    lines.push(format!("SUMMARY:{}", ics_edit::escape(&ev.title)));
    if !location.trim().is_empty() {
        lines.push(format!("LOCATION:{}", ics_edit::escape(&location)));
    }
    if !description.trim().is_empty() {
        lines.push(format!("DESCRIPTION:{}", ics_edit::escape(&description)));
    }
    if let Meeting::Link(url) = &ev.meeting {
        lines.push(format!("URL:{url}"));
    }
    if let Some(m) = ev.alarm.minutes() {
        lines.extend(ics_edit::alarm_lines(m));
    }
    lines.push("END:VEVENT".into());
    lines.push("END:VCALENDAR".into());
    lines.iter().map(|l| ics_edit::fold(l)).collect::<Vec<_>>().join("\r\n") + "\r\n"
}

fn normalize_url(url: &str) -> String {
    if url.contains("://") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

struct DavCalendar {
    url: String,
    name: String,
    color: Option<String>,
    feed: Option<String>,
}

fn fetch_feed(feed: &str, range: &FetchRange, account_id: &str, cal_url: &str) -> Result<Vec<Event>> {
    let text = ics::fetch_feed(feed)?;
    Ok(ical::expand(&ical::parse(&text), range, account_id, cal_url))
}

fn discover(agent: &ureq::Agent, base: &str, auth: &str) -> Result<Vec<DavCalendar>> {
    let base_url = Url::parse(base).context("Invalid server URL")?;

    let principal = match find_principal(agent, base_url.as_str(), auth) {
        Ok(Some(p)) => Some(p),
        first => {
            let wk = base_url.join("/.well-known/caldav")?;
            match find_principal(agent, wk.as_str(), auth) {
                Ok(Some(p)) => Some(p),
                _ => {
                    first?;
                    None
                }
            }
        }
    };

    let home = match &principal {
        Some(p) => {
            let (url, xml) = dav(agent, "PROPFIND", p, "0", PROPFIND_HOME, auth)?;
            parse_multistatus(&xml)?
                .into_iter()
                .find_map(|r| r.home)
                .and_then(|h| join(&url, &h))
                .unwrap_or_else(|| p.clone())
        }
        None => base_url.to_string(),
    };

    let mut calendars = list_calendars(agent, &home, "1", auth)?;
    if calendars.is_empty() {
        calendars = list_calendars(agent, base_url.as_str(), "0", auth)?;
    }
    if calendars.is_empty() {
        bail!("No calendars found on this server");
    }
    Ok(calendars)
}

fn find_principal(agent: &ureq::Agent, url: &str, auth: &str) -> Result<Option<String>> {
    let (final_url, xml) = dav(agent, "PROPFIND", url, "0", PROPFIND_PRINCIPAL, auth)?;
    Ok(parse_multistatus(&xml)?
        .into_iter()
        .find_map(|r| r.principal)
        .and_then(|p| join(&final_url, &p)))
}

fn list_calendars(agent: &ureq::Agent, url: &str, depth: &str, auth: &str) -> Result<Vec<DavCalendar>> {
    let (final_url, xml) = dav(agent, "PROPFIND", url, depth, PROPFIND_CALENDARS, auth)?;
    Ok(parse_multistatus(&xml)?
        .into_iter()
        .filter(|r| r.is_calendar || (r.is_subscription && r.source.is_some()))
        .filter(|r| r.components.is_empty() || r.components.iter().any(|c| c.eq_ignore_ascii_case("VEVENT")))
        .filter_map(|r| {
            let url = join(&final_url, &r.href)?;
            let name = r
                .name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| url.trim_end_matches('/').rsplit('/').next().unwrap_or("Calendar").to_string());
            let color = r.color.filter(|c| c.starts_with('#') && c.len() >= 7).map(|c| c[..7].to_string());
            let feed = if r.is_subscription { r.source.clone() } else { None };
            Some(DavCalendar { url, name, color, feed })
        })
        .collect())
}

fn fetch_events(agent: &ureq::Agent, auth: &str, cal_url: &str, range: &FetchRange, account_id: &str) -> Result<Vec<Event>> {
    let fmt = "%Y%m%dT%H%M%SZ";
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
<d:prop><c:calendar-data/></d:prop>
<c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT">
<c:time-range start="{}" end="{}"/>
</c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
        range.start.format(fmt),
        range.end.format(fmt)
    );
    let (final_url, xml) = dav(agent, "REPORT", cal_url, "1", &body, auth)?;
    let mut events = Vec::new();
    for r in parse_multistatus(&xml)? {
        if let Some(data) = r.data {
            let parsed = ical::parse(&data);
            let source = join(&final_url, &r.href);
            events.extend(ical::expand(&parsed, range, account_id, cal_url).into_iter().map(|mut e| {
                e.source = source.clone();
                e
            }));
        }
    }
    Ok(events)
}

fn dav(agent: &ureq::Agent, method: &str, url: &str, depth: &str, body: &str, auth: &str) -> Result<(String, String)> {
    let mut url = url.to_string();
    for _ in 0..6 {
        let result = agent
            .request(method, &url)
            .set("Authorization", auth)
            .set("Depth", depth)
            .set("Content-Type", "application/xml; charset=utf-8")
            .send_string(body);
        let resp = match result {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) if (300..400).contains(&code) => r,
            Err(ureq::Error::Status(401, _)) => bail!("Authentication failed – check the username and (app) password"),
            Err(e) => return Err(net::error(e)),
        };
        if (300..400).contains(&resp.status()) {
            let location = resp.header("Location").ok_or_else(|| anyhow!("Redirect without Location"))?;
            url = Url::parse(&url)?.join(location)?.to_string();
            continue;
        }
        let final_url = resp.get_url().to_string();
        return Ok((final_url, net::read_body(resp)?));
    }
    bail!("Too many redirects")
}

fn join(base: &str, href: &str) -> Option<String> {
    Url::parse(base).ok()?.join(href.trim()).ok().map(|u| u.to_string())
}

#[derive(Default)]
struct DavResponse {
    href: String,
    principal: Option<String>,
    home: Option<String>,
    is_calendar: bool,
    is_subscription: bool,
    source: Option<String>,
    name: Option<String>,
    color: Option<String>,
    components: Vec<String>,
    data: Option<String>,
}

fn is(node: &roxmltree::Node, ns: &str, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name && node.tag_name().namespace() == Some(ns)
}

fn all_text(node: &roxmltree::Node) -> String {
    node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect()
}

fn href_in(node: &roxmltree::Node) -> Option<String> {
    node.children().find(|c| is(c, DAV, "href")).map(|h| all_text(&h).trim().to_string())
}

fn parse_multistatus(xml: &str) -> Result<Vec<DavResponse>> {
    let doc = roxmltree::Document::parse(xml).context("Server returned invalid XML")?;
    let mut out = Vec::new();
    for resp in doc.descendants().filter(|n| is(n, DAV, "response")) {
        let mut r = DavResponse { href: href_in(&resp).unwrap_or_default(), ..Default::default() };
        for propstat in resp.children().filter(|n| is(n, DAV, "propstat")) {
            let ok = propstat
                .children()
                .find(|n| is(n, DAV, "status"))
                .map(|s| all_text(&s).contains(" 200"))
                .unwrap_or(true);
            if !ok {
                continue;
            }
            for prop in propstat.children().filter(|n| is(n, DAV, "prop")) {
                for p in prop.children().filter(|n| n.is_element()) {
                    let tag = p.tag_name();
                    match (tag.namespace().unwrap_or(""), tag.name()) {
                        (DAV, "current-user-principal") => r.principal = href_in(&p),
                        (CALDAV, "calendar-home-set") => r.home = href_in(&p),
                        (DAV, "resourcetype") => {
                            r.is_calendar = p.children().any(|c| is(&c, CALDAV, "calendar"));
                            r.is_subscription = p.children().any(|c| is(&c, CALSERVER, "subscribed"));
                        }
                        (CALSERVER, "source") => {
                            r.source = href_in(&p).or_else(|| Some(all_text(&p).trim().to_string())).filter(|s| !s.is_empty())
                        }
                        (DAV, "displayname") => r.name = Some(all_text(&p).trim().to_string()),
                        (APPLE, "calendar-color") => r.color = Some(all_text(&p).trim().to_string()),
                        (CALDAV, "supported-calendar-component-set") => {
                            r.components = p
                                .children()
                                .filter(|c| is(c, CALDAV, "comp"))
                                .filter_map(|c| c.attribute("name").map(str::to_owned))
                                .collect();
                        }
                        (CALDAV, "calendar-data") => r.data = Some(all_text(&p)),
                        _ => {}
                    }
                }
            }
        }
        out.push(r);
    }
    Ok(out)
}
