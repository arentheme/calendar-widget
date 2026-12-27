use super::{calendar_enabled, fetch_parallel, DiscoveredCalendar, Job, SyncOutput};
use crate::model::{find_meeting_url, Alarm, Event, FetchRange, Meeting, NewEvent, Repeat, Scope, When};
use crate::net;
use crate::oauth::{Session, MICROSOFT};
use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, SecondsFormat, TimeZone, Utc};
use serde_json::{json, Value};

const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const PREFER_UTC: (&str, &str) = ("Prefer", "outlook.timezone=\"UTC\"");

pub fn sync(job: &mut Job) -> Result<SyncOutput> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &MICROSOFT, creds: &job.microsoft, secret: &mut job.secret };

    let me = session.get_json(&format!("{GRAPH}/me?$select=mail,userPrincipalName"), &[])?;
    let label = me["mail"].as_str().or(me["userPrincipalName"].as_str()).map(str::to_owned);

    let mut calendars = Vec::new();
    let mut next = Some(format!("{GRAPH}/me/calendars?$top=100&$select=id,name,hexColor,color,isDefaultCalendar,canEdit"));
    while let Some(url) = next.take() {
        let v = session.get_json(&url, &[])?;
        for c in v["value"].as_array().into_iter().flatten() {
            let Some(id) = c["id"].as_str() else { continue };
            let hex = c["hexColor"].as_str().filter(|h| h.starts_with('#')).map(str::to_owned);
            calendars.push(DiscoveredCalendar {
                id: id.to_string(),
                name: c["name"].as_str().unwrap_or("Calendar").to_string(),
                color: hex.or_else(|| named_color(c["color"].as_str().unwrap_or("")).map(str::to_owned)),
                default_enabled: c["isDefaultCalendar"].as_bool().unwrap_or(false),
                writable: c["canEdit"].as_bool().unwrap_or(false),
            });
        }
        next = v["@odata.nextLink"].as_str().map(str::to_owned);
    }

    let enabled: Vec<&DiscoveredCalendar> = calendars
        .iter()
        .filter(|c| calendar_enabled(&job.account, &c.id, c.default_enabled))
        .collect();
    let (account_id, range) = (job.account.id.clone(), job.range);
    let events = fetch_parallel(&agent, &MICROSOFT, &job.microsoft, &mut job.secret, &enabled, |s, cal| {
        fetch_events(s, &cal.id, &range, &account_id)
    })?;
    Ok(SyncOutput { label, calendars, events })
}

pub fn create(job: &mut Job, ev: &NewEvent) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &MICROSOFT, creds: &job.microsoft, secret: &mut job.secret };
    let (location, description) = ev.location_and_description();
    let (start, end, all_day) = graph_times(&ev.when);
    let mut body = json!({
        "subject": ev.title,
        "body": { "contentType": "text", "content": description },
        "location": { "displayName": location },
        "isAllDay": all_day,
        "start": { "dateTime": start, "timeZone": "UTC" },
        "end": { "dateTime": end, "timeZone": "UTC" },
    });
    if ev.repeat.rrule().is_some() {
        let (start, end, zone) = local_times(&ev.when);
        body["start"] = json!({ "dateTime": start, "timeZone": zone });
        body["end"] = json!({ "dateTime": end, "timeZone": zone });
        body["recurrence"] = recurrence(ev.repeat, ev.when.local_days().0, None);
    }
    reminder(&ev.alarm, body.as_object_mut().expect("object"));
    let url = format!("{GRAPH}/me/calendars/{}/events", net::encode_segment(&ev.calendar_id));
    if ev.meeting == Meeting::Native {
        let mut with_teams = body.clone();
        with_teams["isOnlineMeeting"] = json!(true);
        with_teams["onlineMeetingProvider"] = json!("teamsForBusiness");
        if session.send_json("POST", &url, &with_teams).is_ok() {
            return Ok(());
        }
        body["isOnlineMeeting"] = json!(false);
    }
    session.send_json("POST", &url, &body)?;
    Ok(())
}

fn reminder(alarm: &Alarm, body: &mut serde_json::Map<String, Value>) {
    match alarm {
        Alarm::Unchanged => {}
        Alarm::None => {
            body.insert("isReminderOn".into(), json!(false));
        }
        Alarm::Before(m) => {
            body.insert("isReminderOn".into(), json!(true));
            body.insert("reminderMinutesBeforeStart".into(), json!(m));
        }
    }
}

fn reminder_if_changed(alarm: &Alarm, original: &Event, body: &mut serde_json::Map<String, Value>) {
    if *alarm != Alarm::Unchanged && alarm.preview(&original.alarms) != original.alarms {
        reminder(alarm, body);
    }
}

fn local_times(w: &When) -> (String, String, String) {
    let zone = crate::platform::windows_time_zone().unwrap_or_else(|| "UTC".into());
    let utc = zone == "UTC";
    let f = |t: &DateTime<Utc>| {
        if utc { t.naive_utc() } else { t.with_timezone(&Local).naive_local() }.format("%Y-%m-%dT%H:%M:%S").to_string()
    };
    match w {
        When::AllDay { start, end } => (format!("{start}T00:00:00"), format!("{end}T00:00:00"), zone),
        When::Timed { start, end } => (f(start), f(end), zone),
    }
}

fn recurrence(repeat: Repeat, first: NaiveDate, range: Option<&Value>) -> Value {
    const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    let weekday = DAYS[first.weekday().num_days_from_monday() as usize];
    let pattern = match repeat {
        Repeat::Daily => json!({ "type": "daily", "interval": 1 }),
        Repeat::Weekdays => json!({ "type": "weekly", "interval": 1, "daysOfWeek": &DAYS[..5], "firstDayOfWeek": "monday" }),
        Repeat::Weekly => json!({ "type": "weekly", "interval": 1, "daysOfWeek": [weekday] }),
        Repeat::Monthly => json!({ "type": "absoluteMonthly", "interval": 1, "dayOfMonth": first.day() }),
        _ => json!({ "type": "absoluteYearly", "interval": 1, "dayOfMonth": first.day(), "month": first.month() }),
    };
    let mut range = range.cloned().filter(Value::is_object).unwrap_or_else(|| json!({ "type": "noEnd" }));
    range["startDate"] = json!(first.format("%Y-%m-%d").to_string());
    json!({ "pattern": pattern, "range": range })
}

pub fn update(job: &mut Job, event_id: &str, ev: &NewEvent, original: &Event, scope: Scope) -> Result<()> {
    if let (Scope::All, Some(series)) = (scope, &original.series_id) {
        return update_series(job, series, ev, original);
    }
    let mut body = serde_json::Map::new();
    if ev.title != original.title {
        body.insert("subject".into(), json!(ev.title));
    }
    if ev.location != original.location {
        body.insert("location".into(), json!({ "displayName": ev.location }));
    }
    if ev.description != original.description {
        body.insert("body".into(), json!({ "contentType": "text", "content": ev.description }));
    }
    if ev.when != original.when {
        let (start, end, all_day) = graph_times(&ev.when);
        body.insert("isAllDay".into(), json!(all_day));
        body.insert("start".into(), json!({ "dateTime": start, "timeZone": "UTC" }));
        body.insert("end".into(), json!({ "dateTime": end, "timeZone": "UTC" }));
    }
    if !original.recurring && ev.repeat.rrule().is_some() {
        let (start, end, zone) = local_times(&ev.when);
        body.insert("isAllDay".into(), json!(ev.when.is_all_day()));
        body.insert("start".into(), json!({ "dateTime": start, "timeZone": zone }));
        body.insert("end".into(), json!({ "dateTime": end, "timeZone": zone }));
        body.insert("recurrence".into(), recurrence(ev.repeat, ev.when.local_days().0, None));
    }
    reminder_if_changed(&ev.alarm, original, &mut body);
    if body.is_empty() {
        return Ok(());
    }
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &MICROSOFT, creds: &job.microsoft, secret: &mut job.secret };
    session.send_json("PATCH", &format!("{GRAPH}/me/events/{}", net::encode_segment(event_id)), &Value::Object(body))?;
    Ok(())
}

fn update_series(job: &mut Job, series_id: &str, ev: &NewEvent, original: &Event) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &MICROSOFT, creds: &job.microsoft, secret: &mut job.secret };
    let url = format!("{GRAPH}/me/events/{}", net::encode_segment(series_id));
    let master = session.get_json(&format!("{url}?$select=start,end,isAllDay,recurrence"), &[])?;

    let mut body = serde_json::Map::new();
    if ev.title != original.title {
        body.insert("subject".into(), json!(ev.title));
    }
    if ev.location != original.location {
        body.insert("location".into(), json!({ "displayName": ev.location }));
    }
    if ev.description != original.description {
        body.insert("body".into(), json!({ "contentType": "text", "content": ev.description }));
    }
    let master_start = master["start"]["dateTime"].as_str().and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").ok());
    let zone = master["start"]["timeZone"].as_str().unwrap_or("UTC").to_string();
    let mut first_day = master_start.map(|s| s.date());
    if ev.when != original.when {
        let local = |t: &DateTime<Utc>| t.with_timezone(&Local).naive_local();
        let fmt = |n: NaiveDateTime| n.format("%Y-%m-%dT%H:%M:%S").to_string();
        let (start, end, all_day) = match (&original.when, &ev.when, master_start) {
            (When::Timed { start: o, .. }, When::Timed { start, end }, Some(m)) if master["isAllDay"] != true => {
                let s = m + (local(start) - local(o));
                (s, s + (*end - *start), false)
            }
            (When::AllDay { start: o, .. }, When::AllDay { start, end }, Some(m)) => {
                let s = m + (*start - *o);
                (s, s + (*end - *start), true)
            }
            (_, w, m) => {
                let k = m.map(|m| m.date() - original.when.local_days().0).unwrap_or_else(Duration::zero);
                match w {
                    When::AllDay { start, end } => {
                        let s = (*start + k).and_hms_opt(0, 0, 0).unwrap_or_default();
                        (s, s + (*end - *start), true)
                    }
                    When::Timed { start, end } => {
                        let s = local(start) + k;
                        (s, s + (*end - *start), false)
                    }
                }
            }
        };
        first_day = Some(start.date());
        body.insert("isAllDay".into(), json!(all_day));
        body.insert("start".into(), json!({ "dateTime": fmt(start), "timeZone": zone }));
        body.insert("end".into(), json!({ "dateTime": fmt(end), "timeZone": zone }));
    }
    match ev.repeat {
        Repeat::Unchanged => {
            if let (Some(d), true) = (first_day, body.contains_key("start") && master["recurrence"].is_object()) {
                let mut r = master["recurrence"].clone();
                r["range"]["startDate"] = json!(d.format("%Y-%m-%d").to_string());
                body.insert("recurrence".into(), r);
            }
        }
        Repeat::None => {
            body.insert("recurrence".into(), Value::Null);
        }
        r => {
            let first = first_day.unwrap_or_else(|| original.when.local_days().0);
            body.insert("recurrence".into(), recurrence(r, first, master["recurrence"].get("range")));
        }
    }
    reminder_if_changed(&ev.alarm, original, &mut body);
    if body.is_empty() {
        return Ok(());
    }
    session.send_json("PATCH", &url, &Value::Object(body))?;
    Ok(())
}

pub fn delete(job: &mut Job, event_id: &str) -> Result<()> {
    let agent = net::agent(true);
    let mut session = Session { agent: &agent, spec: &MICROSOFT, creds: &job.microsoft, secret: &mut job.secret };
    session.delete(&format!("{GRAPH}/me/events/{}", net::encode_segment(event_id)))
}

fn graph_times(w: &When) -> (String, String, bool) {
    match w {
        When::AllDay { start, end } => (format!("{start}T00:00:00"), format!("{end}T00:00:00"), true),
        When::Timed { start, end } => {
            (start.format("%Y-%m-%dT%H:%M:%S").to_string(), end.format("%Y-%m-%dT%H:%M:%S").to_string(), false)
        }
    }
}

fn fetch_events(s: &mut Session, cal_id: &str, range: &FetchRange, account_id: &str) -> Result<Vec<Event>> {
    let mut url = url::Url::parse(&format!("{GRAPH}/me/calendars/{}/calendarView", net::encode_segment(cal_id)))?;
    url.query_pairs_mut()
        .append_pair("startDateTime", &range.start.to_rfc3339_opts(SecondsFormat::Secs, true))
        .append_pair("endDateTime", &range.end.to_rfc3339_opts(SecondsFormat::Secs, true))
        .append_pair("$top", "500")
        .append_pair(
            "$select",
            "id,subject,start,end,isAllDay,location,webLink,onlineMeeting,isCancelled,responseStatus,bodyPreview,type,seriesMasterId,isReminderOn,reminderMinutesBeforeStart",
        );

    let mut events = Vec::new();
    let mut next = Some(url.to_string());
    while let Some(u) = next.take() {
        let v = s.get_json(&u, &[PREFER_UTC])?;
        for item in v["value"].as_array().into_iter().flatten() {
            if let Some(ev) = parse_event(item, account_id, cal_id) {
                events.push(ev);
            }
        }
        next = v["@odata.nextLink"].as_str().map(str::to_owned);
    }
    Ok(events)
}

fn parse_event(it: &Value, account_id: &str, cal_id: &str) -> Option<Event> {
    if it["isCancelled"].as_bool() == Some(true) || it["responseStatus"]["response"] == "declined" {
        return None;
    }
    let start = graph_time(it["start"]["dateTime"].as_str()?)?;
    let end = it["end"]["dateTime"].as_str().and_then(graph_time).unwrap_or(start);
    let when = if it["isAllDay"].as_bool() == Some(true) {
        When::AllDay { start: start.date_naive(), end: end.date_naive().max(start.date_naive().succ_opt()?) }
    } else {
        When::Timed { start, end }
    };
    let location = it["location"]["displayName"].as_str().unwrap_or("").to_string();
    let join_url = it["onlineMeeting"]["joinUrl"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| find_meeting_url(&[&location, it["bodyPreview"].as_str().unwrap_or("")]));

    Some(Event {
        id: it["id"].as_str().unwrap_or("").to_string(),
        account_id: account_id.to_string(),
        calendar_id: cal_id.to_string(),
        title: it["subject"].as_str().unwrap_or("").to_string(),
        location,
        description: it["bodyPreview"].as_str().unwrap_or("").to_string(),
        when,
        join_url,
        web_url: it["webLink"].as_str().map(str::to_owned),
        source: it["id"].as_str().map(str::to_owned),
        recurring: it["type"].as_str().is_some_and(|t| t != "singleInstance"),
        recurrence_id: None,
        rrule: None,
        series_id: it["seriesMasterId"].as_str().map(str::to_owned),
        alarms: match (it["isReminderOn"].as_bool(), it["reminderMinutesBeforeStart"].as_i64()) {
            (Some(true), Some(m)) => vec![m],
            _ => Vec::new(),
        },
    })
}

fn graph_time(s: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f")
        .ok()
        .map(|n| Utc.from_utc_datetime(&n))
}

fn named_color(name: &str) -> Option<&'static str> {
    Some(match name {
        "lightBlue" => "#4f9ee8",
        "lightGreen" => "#5fb85b",
        "lightOrange" => "#f2994a",
        "lightGray" => "#9aa0a6",
        "lightYellow" => "#e8c547",
        "lightTeal" => "#3fb6b0",
        "lightPink" => "#e87ab3",
        "lightBrown" => "#b08a64",
        "lightRed" => "#e8605a",
        _ => return None,
    })
}
