use super::{calendar_enabled, fetch_parallel, random_id, DiscoveredCalendar, Job, SyncOutput};
use crate::model::{find_meeting_url, Alarm, Event, FetchRange, Meeting, NewEvent, Repeat, Scope, When};
use crate::net;
use crate::oauth::{Session, GOOGLE};
use anyhow::Result;
use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, Utc};
use serde_json::{json, Value};
use std::collections::HashMap;

const API: &str = "https://www.googleapis.com/calendar/v3";

pub fn sync(job: &mut Job) -> Result<SyncOutput> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &GOOGLE, creds: &job.google, secret: &mut job.secret };

    let list = session.get_json(&format!("{API}/users/me/calendarList?maxResults=250"), &[])?;
    let mut label = None;
    let mut calendars = Vec::new();
    let mut defaults: HashMap<String, Vec<i64>> = HashMap::new();
    for item in list["items"].as_array().into_iter().flatten() {
        let Some(id) = item["id"].as_str() else { continue };
        if item["primary"].as_bool() == Some(true) {
            label = Some(id.to_string());
        }
        defaults.insert(id.to_string(), popup_minutes(&item["defaultReminders"]));
        let name = item["summaryOverride"].as_str().or(item["summary"].as_str()).unwrap_or(id);
        calendars.push(DiscoveredCalendar {
            id: id.to_string(),
            name: name.to_string(),
            color: item["backgroundColor"].as_str().map(str::to_owned),
            default_enabled: item["selected"].as_bool().unwrap_or(false) || item["primary"].as_bool() == Some(true),
            writable: matches!(item["accessRole"].as_str(), Some("owner" | "writer")),
        });
    }

    let enabled: Vec<&DiscoveredCalendar> = calendars
        .iter()
        .filter(|c| calendar_enabled(&job.account, &c.id, c.default_enabled))
        .collect();

    let (account_id, range) = (job.account.id.clone(), job.range);
    let events = fetch_parallel(&agent, &GOOGLE, &job.google, &mut job.secret, &enabled, |s, cal| {
        fetch_events(s, &cal.id, &range, &account_id, defaults.get(&cal.id).map(Vec::as_slice).unwrap_or(&[]))
    })?;
    Ok(SyncOutput { label, calendars, events })
}

pub fn create(job: &mut Job, ev: &NewEvent) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &GOOGLE, creds: &job.google, secret: &mut job.secret };
    let (location, description) = ev.location_and_description();
    let time = |w: &When, end: bool| match w {
        When::AllDay { start, end: e } => json!({ "date": (if end { *e } else { *start }).format("%Y-%m-%d").to_string() }),
        When::Timed { start, end: e } => {
            json!({ "dateTime": (if end { *e } else { *start }).to_rfc3339_opts(SecondsFormat::Secs, true) })
        }
    };
    let mut body = json!({
        "summary": ev.title,
        "location": location,
        "description": description,
        "start": time(&ev.when, false),
        "end": time(&ev.when, true),
    });
    if let Some(rule) = ev.repeat.rrule() {
        body["recurrence"] = json!([format!("RRULE:{rule}")]);
        if !ev.when.is_all_day() {
            let tz = local_zone();
            body["start"]["timeZone"] = json!(tz);
            body["end"]["timeZone"] = json!(tz);
        }
    }
    if let Some(r) = reminders(ev.alarm) {
        body["reminders"] = r;
    }
    if ev.meeting == Meeting::Native {
        body["conferenceData"] = json!({
            "createRequest": { "requestId": random_id(), "conferenceSolutionKey": { "type": "hangoutsMeet" } }
        });
    }
    let url = format!("{API}/calendars/{}/events?conferenceDataVersion=1", net::encode_segment(&ev.calendar_id));
    session.send_json("POST", &url, &body)?;
    Ok(())
}

fn google_time(w: &When, end: bool) -> Value {
    match w {
        When::AllDay { start, end: e } => {
            json!({ "date": (if end { *e } else { *start }).format("%Y-%m-%d").to_string(), "dateTime": null })
        }
        When::Timed { start, end: e } => json!({
            "dateTime": (if end { *e } else { *start }).to_rfc3339_opts(SecondsFormat::Secs, true),
            "date": null,
        }),
    }
}

fn reminders(alarm: Alarm) -> Option<Value> {
    let overrides = match alarm {
        Alarm::Unchanged => return None,
        Alarm::None => json!([]),
        Alarm::Before(m) => json!([{ "method": "popup", "minutes": m }]),
    };
    Some(json!({ "useDefault": false, "overrides": overrides }))
}

fn alarm_changed(alarm: Alarm, original: &Event) -> bool {
    alarm != Alarm::Unchanged && alarm.preview(&original.alarms) != original.alarms
}

fn popup_minutes(list: &Value) -> Vec<i64> {
    let mut out: Vec<i64> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["method"].as_str().unwrap_or("popup") == "popup")
        .filter_map(|r| r["minutes"].as_i64())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn local_zone() -> String {
    crate::platform::iana_time_zone().unwrap_or_else(|| "UTC".into())
}

pub fn update(job: &mut Job, event_id: &str, ev: &NewEvent, original: &Event, scope: Scope) -> Result<()> {
    if let (Scope::All, Some(series)) = (scope, &original.series_id) {
        return update_series(job, series, ev, original);
    }
    let mut body = serde_json::Map::new();
    if ev.title != original.title {
        body.insert("summary".into(), json!(ev.title));
    }
    if ev.location != original.location {
        body.insert("location".into(), json!(ev.location));
    }
    if ev.description != original.description {
        body.insert("description".into(), json!(ev.description));
    }
    let make_series = !original.recurring && ev.repeat.rrule().is_some();
    if ev.when != original.when || make_series {
        let (mut start, mut end) = (google_time(&ev.when, false), google_time(&ev.when, true));
        if make_series && !ev.when.is_all_day() {
            start["timeZone"] = json!(local_zone());
            end["timeZone"] = json!(local_zone());
        }
        body.insert("start".into(), start);
        body.insert("end".into(), end);
    }
    if let (true, Some(rule)) = (make_series, ev.repeat.rrule()) {
        body.insert("recurrence".into(), json!([format!("RRULE:{rule}")]));
    }
    if alarm_changed(ev.alarm, original) {
        body.insert("reminders".into(), reminders(ev.alarm).unwrap_or_default());
    }
    if body.is_empty() {
        return Ok(());
    }
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &GOOGLE, creds: &job.google, secret: &mut job.secret };
    let url =
        format!("{API}/calendars/{}/events/{}", net::encode_segment(&original.calendar_id), net::encode_segment(event_id));
    session.send_json("PATCH", &url, &Value::Object(body))?;
    Ok(())
}

fn update_series(job: &mut Job, series_id: &str, ev: &NewEvent, original: &Event) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &GOOGLE, creds: &job.google, secret: &mut job.secret };
    let url =
        format!("{API}/calendars/{}/events/{}", net::encode_segment(&original.calendar_id), net::encode_segment(series_id));
    let master = session.get_json(&url, &[])?;

    let mut body = serde_json::Map::new();
    if ev.title != original.title {
        body.insert("summary".into(), json!(ev.title));
    }
    if ev.location != original.location {
        body.insert("location".into(), json!(ev.location));
    }
    if ev.description != original.description {
        body.insert("description".into(), json!(ev.description));
    }
    if ev.when != original.when {
        let zone = master["start"]["timeZone"].as_str().map(str::to_owned).unwrap_or_else(local_zone);
        let master_date = master["start"]["date"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
        let master_time = master["start"]["dateTime"].as_str().and_then(rfc3339);
        let new_when = match (&original.when, &ev.when, master_date, master_time) {
            (When::AllDay { start: o, .. }, When::AllDay { start, end }, Some(d), _) => {
                let s = d + (*start - *o);
                When::AllDay { start: s, end: s + (*end - *start) }
            }
            (When::Timed { start: o, .. }, When::Timed { start, end }, _, Some(t)) => {
                let s = t + (*start - *o);
                When::Timed { start: s, end: s + (*end - *start) }
            }
            _ => {
                let first = master_date.or(master_time.map(|t| t.with_timezone(&chrono::Local).date_naive()));
                let k = first.map(|f| f - original.when.local_days().0).unwrap_or_else(Duration::zero);
                match &ev.when {
                    When::AllDay { start, end } => When::AllDay { start: *start + k, end: *end + k },
                    When::Timed { start, end } => When::Timed { start: *start + k, end: *end + k },
                }
            }
        };
        let (mut start, mut end) = (google_time(&new_when, false), google_time(&new_when, true));
        if !new_when.is_all_day() {
            start["timeZone"] = json!(zone);
            end["timeZone"] = json!(zone);
        }
        body.insert("start".into(), start);
        body.insert("end".into(), end);
    }
    match ev.repeat {
        Repeat::Unchanged => {}
        Repeat::None => {
            body.insert("recurrence".into(), json!([]));
        }
        r => {
            let mut lines: Vec<Value> = master["recurrence"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| !l.as_str().is_some_and(|s| s.to_ascii_uppercase().starts_with("RRULE")))
                .cloned()
                .collect();
            lines.insert(0, json!(format!("RRULE:{}", r.rrule().unwrap_or_default())));
            body.insert("recurrence".into(), Value::Array(lines));
        }
    }
    if alarm_changed(ev.alarm, original) {
        body.insert("reminders".into(), reminders(ev.alarm).unwrap_or_default());
    }
    if body.is_empty() {
        return Ok(());
    }
    session.send_json("PATCH", &url, &Value::Object(body))?;
    Ok(())
}

pub fn delete(job: &mut Job, event_id: &str, calendar_id: &str) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &GOOGLE, creds: &job.google, secret: &mut job.secret };
    session.delete(&format!("{API}/calendars/{}/events/{}", net::encode_segment(calendar_id), net::encode_segment(event_id)))
}

fn fetch_events(s: &mut Session, cal_id: &str, range: &FetchRange, account_id: &str, defaults: &[i64]) -> Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut page: Option<String> = None;
    loop {
        let mut url = url::Url::parse(&format!("{API}/calendars/{}/events", net::encode_segment(cal_id)))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("timeMin", &range.start.to_rfc3339_opts(SecondsFormat::Secs, true))
                .append_pair("timeMax", &range.end.to_rfc3339_opts(SecondsFormat::Secs, true))
                .append_pair("singleEvents", "true")
                .append_pair("maxResults", "2500");
            if let Some(p) = &page {
                q.append_pair("pageToken", p);
            }
        }
        let v = s.get_json(url.as_str(), &[])?;
        for item in v["items"].as_array().into_iter().flatten() {
            if let Some(ev) = parse_event(item, account_id, cal_id, defaults) {
                events.push(ev);
            }
        }
        match v["nextPageToken"].as_str() {
            Some(p) => page = Some(p.to_string()),
            None => break,
        }
    }
    Ok(events)
}

fn parse_event(it: &Value, account_id: &str, cal_id: &str, defaults: &[i64]) -> Option<Event> {
    if it["status"] == "cancelled" {
        return None;
    }
    let declined = it["attendees"].as_array().is_some_and(|a| {
        a.iter().any(|x| x["self"].as_bool() == Some(true) && x["responseStatus"] == "declined")
    });
    if declined {
        return None;
    }

    let when = if let Some(d) = it["start"]["date"].as_str() {
        let start = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
        let end = it["end"]["date"]
            .as_str()
            .and_then(|e| NaiveDate::parse_from_str(e, "%Y-%m-%d").ok())
            .unwrap_or(start + Duration::days(1));
        When::AllDay { start, end }
    } else {
        let start = rfc3339(it["start"]["dateTime"].as_str()?)?;
        let end = it["end"]["dateTime"].as_str().and_then(rfc3339).unwrap_or(start);
        When::Timed { start, end }
    };

    let all_day = when.is_all_day();
    let location = it["location"].as_str().unwrap_or("").to_string();
    let video = it["conferenceData"]["entryPoints"]
        .as_array()
        .and_then(|eps| eps.iter().find(|e| e["entryPointType"] == "video"))
        .and_then(|e| e["uri"].as_str());
    let join_url = it["hangoutLink"]
        .as_str()
        .or(video)
        .map(str::to_owned)
        .or_else(|| find_meeting_url(&[&location, it["description"].as_str().unwrap_or("")]));

    Some(Event {
        id: it["id"].as_str().unwrap_or("").to_string(),
        account_id: account_id.to_string(),
        calendar_id: cal_id.to_string(),
        title: it["summary"].as_str().unwrap_or("").to_string(),
        location,
        description: it["description"].as_str().unwrap_or("").to_string(),
        when,
        join_url,
        web_url: it["htmlLink"].as_str().map(str::to_owned),
        source: it["id"].as_str().map(str::to_owned),
        recurring: it["recurringEventId"].is_string() || it["recurrence"].is_array(),
        recurrence_id: None,
        rrule: None,
        series_id: it["recurringEventId"].as_str().map(str::to_owned),
        alarms: if it["reminders"]["useDefault"].as_bool().unwrap_or(true) {
            if all_day { Vec::new() } else { defaults.to_vec() }
        } else {
            popup_minutes(&it["reminders"]["overrides"])
        },
    })
}

fn rfc3339(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}
