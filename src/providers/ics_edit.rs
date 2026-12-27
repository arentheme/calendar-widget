use crate::ical::{self, Moment, Prop};
use crate::model::{Alarm, NewEvent, Repeat, When};
use anyhow::{bail, Result};
use chrono::{DateTime, Duration, Local, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

pub enum Change<'a> {
    Single,
    Occurrence(&'a str),
    Series { old: &'a When },
}

const EDITED: &[&str] =
    &["DTSTART", "DTEND", "DURATION", "SUMMARY", "LOCATION", "DESCRIPTION", "X-ALT-DESC", "DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];

enum Item {
    Line(String),
    Event(Vec<String>),
}

struct Doc {
    items: Vec<Item>,
}

fn prop_name(line: &str) -> String {
    line.split([':', ';']).next().unwrap_or("").trim().to_ascii_uppercase()
}

fn value_of(line: &str) -> &str {
    line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("")
}

impl Doc {
    fn parse(ics: &str) -> Doc {
        let mut items = Vec::new();
        let mut current: Option<Vec<String>> = None;
        let mut depth = 0usize;
        for line in ical::unfold(ics) {
            let name = prop_name(&line);
            if let Some(block) = current.as_mut() {
                block.push(line.clone());
                if name == "BEGIN" {
                    depth += 1;
                } else if name == "END" {
                    depth -= 1;
                    if depth == 0 {
                        items.push(Item::Event(current.take().unwrap_or_default()));
                    }
                }
                continue;
            }
            if name == "BEGIN" && value_of(&line).eq_ignore_ascii_case("VEVENT") {
                current = Some(vec![line]);
                depth = 1;
                continue;
            }
            items.push(Item::Line(line));
        }
        Doc { items }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            let lines: Vec<&String> = match item {
                Item::Line(l) => vec![l],
                Item::Event(b) => b.iter().collect(),
            };
            for l in lines {
                out.push_str(&fold(l));
                out.push_str("\r\n");
            }
        }
        out
    }

    fn events(&self) -> impl Iterator<Item = (usize, &Vec<String>)> {
        self.items.iter().enumerate().filter_map(|(i, it)| match it {
            Item::Event(b) => Some((i, b)),
            Item::Line(_) => None,
        })
    }

    fn block_mut(&mut self, i: usize) -> &mut Vec<String> {
        match &mut self.items[i] {
            Item::Event(b) => b,
            Item::Line(_) => unreachable!("index of a VEVENT"),
        }
    }

    fn master(&self) -> Option<usize> {
        self.events().find(|(_, b)| get(b, "RECURRENCE-ID").is_none()).map(|(i, _)| i)
    }

    fn instances_of(&self, rid: &str) -> Vec<usize> {
        self.events()
            .filter(|(_, b)| get(b, "RECURRENCE-ID").is_some_and(|p| ical::same_instant(&p.tail(), rid)))
            .map(|(i, _)| i)
            .collect()
    }

    fn remove_instances(&mut self) {
        self.items.retain(|it| !matches!(it, Item::Event(b) if get(b, "RECURRENCE-ID").is_some()));
    }
}

fn top_level(block: &[String]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (i, line) in block.iter().enumerate() {
        match prop_name(line).as_str() {
            "BEGIN" => depth += 1,
            "END" => depth = depth.saturating_sub(1),
            _ if depth == 1 => out.push(i),
            _ => {}
        }
    }
    out
}

fn get(block: &[String], name: &str) -> Option<Prop> {
    top_level(block).into_iter().find(|&i| prop_name(&block[i]) == name).and_then(|i| ical::parse_line(&block[i]))
}

fn remove(block: &mut Vec<String>, names: &[&str]) {
    let drop: Vec<usize> = top_level(block).into_iter().filter(|&i| names.contains(&prop_name(&block[i]).as_str())).collect();
    for i in drop.into_iter().rev() {
        block.remove(i);
    }
}

fn push(block: &mut Vec<String>, lines: impl IntoIterator<Item = String>) {
    let end = block.len().saturating_sub(1);
    let at = (1..end).find(|&i| prop_name(&block[i]) == "BEGIN").unwrap_or(end);
    let lines: Vec<String> = lines.into_iter().collect();
    block.splice(at..at, lines);
}

fn utc_text(t: &DateTime<Utc>) -> String {
    t.format("%Y%m%dT%H%M%SZ").to_string()
}

#[derive(Clone)]
enum Zone {
    Tz(Tz, String),
    Floating,
    Utc,
}

fn zone_of(block: &[String]) -> Zone {
    let Some(p) = get(block, "DTSTART") else { return Zone::Utc };
    match ical::moment(&p) {
        Some(Moment::Zoned(_, tz)) => Zone::Tz(tz, p.param("TZID").unwrap_or(tz.name()).to_string()),
        Some(Moment::Floating(_)) => Zone::Floating,
        _ => Zone::Utc,
    }
}

fn local_text(n: &NaiveDateTime) -> String {
    n.format("%Y%m%dT%H%M%S").to_string()
}

fn tzid_param(id: &str) -> String {
    if id.contains([':', ';', ',']) {
        format!(";TZID=\"{id}\"")
    } else {
        format!(";TZID={id}")
    }
}

fn time_lines(when: &When, zone: &Zone) -> [String; 2] {
    match when {
        When::AllDay { start, end } => [
            format!("DTSTART;VALUE=DATE:{}", start.format("%Y%m%d")),
            format!("DTEND;VALUE=DATE:{}", end.format("%Y%m%d")),
        ],
        When::Timed { start, end } => match zone {
            Zone::Tz(tz, id) => {
                let (s, e) = (start.with_timezone(tz).naive_local(), end.with_timezone(tz).naive_local());
                [format!("DTSTART{}:{}", tzid_param(id), local_text(&s)), format!("DTEND{}:{}", tzid_param(id), local_text(&e))]
            }
            Zone::Floating => {
                let (s, e) = (start.with_timezone(&Local).naive_local(), end.with_timezone(&Local).naive_local());
                [format!("DTSTART:{}", local_text(&s)), format!("DTEND:{}", local_text(&e))]
            }
            Zone::Utc => [format!("DTSTART:{}", utc_text(start)), format!("DTEND:{}", utc_text(end))],
        },
    }
}

fn write_fields(block: &mut Vec<String>, ev: &NewEvent, times: [String; 2]) {
    let sequence: u32 = get(block, "SEQUENCE").and_then(|p| p.value.trim().parse().ok()).unwrap_or(0);
    remove(block, EDITED);
    let (location, description) = ev.location_and_description();
    let now = utc_text(&Utc::now());
    let mut lines = vec![format!("DTSTAMP:{now}"), format!("LAST-MODIFIED:{now}"), format!("SEQUENCE:{}", sequence + 1)];
    lines.extend(times);
    lines.push(format!("SUMMARY:{}", escape(&ev.title)));
    if !location.trim().is_empty() {
        lines.push(format!("LOCATION:{}", escape(&location)));
    }
    if !description.trim().is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(&description)));
    }
    push(block, lines);
    set_alarm(block, ev.alarm);
}

pub fn alarm_lines(minutes: i64) -> Vec<String> {
    let sign = if minutes >= 0 { "-" } else { "" };
    let m = minutes.abs();
    let trigger = if m == 0 {
        "PT0S".to_string()
    } else if m % 1440 == 0 {
        format!("P{}D", m / 1440)
    } else {
        format!("PT{}M", m)
    };
    vec![
        "BEGIN:VALARM".into(),
        "ACTION:DISPLAY".into(),
        "DESCRIPTION:Reminder".into(),
        format!("TRIGGER:{sign}{trigger}"),
        "END:VALARM".into(),
    ]
}

fn set_alarm(block: &mut Vec<String>, alarm: Alarm) {
    if alarm == Alarm::Unchanged {
        return;
    }
    let mut out = Vec::with_capacity(block.len());
    let mut skipping = false;
    for line in block.drain(..) {
        let name = prop_name(&line);
        let comp = value_of(&line).trim().to_ascii_uppercase();
        if name == "BEGIN" && comp == "VALARM" {
            skipping = true;
        }
        if !skipping {
            out.push(line);
        } else if name == "END" && comp == "VALARM" {
            skipping = false;
        }
    }
    *block = out;
    if let Some(m) = alarm.minutes() {
        let at = block.len().saturating_sub(1);
        block.splice(at..at, alarm_lines(m));
    }
}

pub fn edit(ics: &str, ev: &NewEvent, change: Change) -> Result<String> {
    let mut doc = Doc::parse(ics);
    match change {
        Change::Single => {
            let events: Vec<usize> = doc.events().map(|(i, _)| i).collect();
            let [i] = events[..] else { bail!("This event is part of a series") };
            let block = doc.block_mut(i);
            let zone = zone_of(block);
            write_fields(block, ev, time_lines(&ev.when, &zone));
            if let Some(rule) = ev.repeat.rrule() {
                remove(block, &["RRULE"]);
                push(block, [format!("RRULE:{rule}")]);
            }
        }
        Change::Occurrence(rid) => {
            let master = doc.master();
            let existing = doc.instances_of(rid);
            match (existing.first(), master) {
                (Some(&i), _) => {
                    let block = doc.block_mut(i);
                    let zone = zone_of(block);
                    write_fields(block, ev, time_lines(&ev.when, &zone));
                }
                (None, Some(m)) => {
                    let mut block = match &doc.items[m] {
                        Item::Event(b) => b.clone(),
                        Item::Line(_) => unreachable!("index of a VEVENT"),
                    };
                    let zone = zone_of(&block);
                    remove(&mut block, &["RRULE", "RDATE", "EXDATE", "RECURRENCE-ID"]);
                    push(&mut block, [format!("RECURRENCE-ID{rid}")]);
                    write_fields(&mut block, ev, time_lines(&ev.when, &zone));
                    doc.items.insert(m + 1, Item::Event(block));
                }
                (None, None) => bail!("The series of this event was not found"),
            }
        }
        Change::Series { old } => edit_series(&mut doc, ev, old)?,
    }
    Ok(doc.render())
}

#[derive(Clone, Copy)]
enum Shift {
    Days(i64),
    Time(Duration),
}

fn shift_values(prop: &Prop, shift: Shift) -> String {
    let moved: Vec<String> = prop
        .value
        .split(',')
        .map(|v| {
            let v = v.trim();
            let date = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y%m%d").ok();
            let dt = |s: &str| NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok();
            let delta = match shift {
                Shift::Days(n) => Duration::days(n),
                Shift::Time(d) => d,
            };
            if v.len() == 8 {
                match (date(v), shift) {
                    (Some(d), Shift::Days(n)) => (d + Duration::days(n)).format("%Y%m%d").to_string(),
                    _ => v.to_string(),
                }
            } else if let Some(s) = v.strip_suffix(['Z', 'z']) {
                dt(s).map(|n| format!("{}Z", local_text(&(n + delta)))).unwrap_or_else(|| v.to_string())
            } else {
                dt(v).map(|n| local_text(&(n + delta))).unwrap_or_else(|| v.to_string())
            }
        })
        .collect();
    let mut p = prop.clone();
    p.value = moved.join(",");
    format!("{}{}", prop.name, p.tail())
}

fn edit_series(doc: &mut Doc, ev: &NewEvent, old: &When) -> Result<()> {
    let m = doc.master().ok_or_else(|| anyhow::anyhow!("The series of this event was not found"))?;
    let block = doc.block_mut(m);
    let zone = zone_of(block);
    let first = get(block, "DTSTART").as_ref().and_then(ical::moment).ok_or_else(|| anyhow::anyhow!("The series has no start"))?;

    let mut shift = None;
    let mut retyped = false;
    let times = match (old, &ev.when, first) {
        (When::AllDay { start: o, .. }, When::AllDay { start, end }, Moment::Date(d)) => {
            let days = (*start - *o).num_days();
            shift = (days != 0).then_some(Shift::Days(days));
            let s = d + Duration::days(days);
            time_lines(&When::AllDay { start: s, end: s + (*end - *start) }, &zone)
        }
        (When::Timed { start: o, .. }, When::Timed { start, end }, first) if !matches!(first, Moment::Date(_)) => {
            let len = *end - *start;
            let new_first = match (&zone, first) {
                (Zone::Tz(tz, _), Moment::Zoned(n, _)) => {
                    let wall = start.with_timezone(tz).naive_local() - o.with_timezone(tz).naive_local();
                    shift = (wall != Duration::zero()).then_some(Shift::Time(wall));
                    tz.from_local_datetime(&(n + wall)).earliest().map(|t| t.with_timezone(&Utc))
                }
                (Zone::Floating, Moment::Floating(n)) => {
                    let wall = start.with_timezone(&Local).naive_local() - o.with_timezone(&Local).naive_local();
                    shift = (wall != Duration::zero()).then_some(Shift::Time(wall));
                    Local.from_local_datetime(&(n + wall)).earliest().map(|t| t.with_timezone(&Utc))
                }
                (_, f) => {
                    let delta = *start - *o;
                    shift = (delta != Duration::zero()).then_some(Shift::Time(delta));
                    Some(f.to_utc() + delta)
                }
            };
            let s = new_first.unwrap_or(*start);
            time_lines(&When::Timed { start: s, end: s + len }, &zone)
        }
        _ => {
            retyped = true;
            let first_day = match first {
                Moment::Date(d) => d,
                f => f.to_utc().with_timezone(&Local).date_naive(),
            };
            let old_day = old.local_days().0;
            let k = Duration::days((first_day - old_day).num_days());
            let when = match &ev.when {
                When::AllDay { start, end } => When::AllDay { start: *start + k, end: *end + k },
                When::Timed { start, end } => When::Timed { start: *start + k, end: *end + k },
            };
            time_lines(&when, &zone)
        }
    };

    let mut drop_instances = retyped;
    if retyped {
        remove(block, &["EXDATE"]);
    } else if let Some(shift) = shift {
        for i in top_level(block) {
            if prop_name(&block[i]) == "EXDATE" {
                if let Some(p) = ical::parse_line(&block[i]) {
                    block[i] = shift_values(&p, shift);
                }
            }
        }
    }

    match ev.repeat {
        Repeat::Unchanged => {}
        Repeat::None => {
            remove(block, &["RRULE", "RDATE", "EXDATE"]);
            drop_instances = true;
        }
        r => {
            let rule = r.rrule().unwrap_or_default();
            let same = get(block, "RRULE").is_some_and(|p| p.value.trim().eq_ignore_ascii_case(rule));
            if !same {
                remove(block, &["RRULE"]);
                push(block, [format!("RRULE:{rule}")]);
                drop_instances = true;
            }
        }
    }
    write_fields(block, ev, times);

    if drop_instances {
        doc.remove_instances();
    } else if let Some(shift) = shift {
        for i in doc.events().map(|(i, _)| i).collect::<Vec<_>>() {
            let block = doc.block_mut(i);
            for j in top_level(block) {
                if prop_name(&block[j]) == "RECURRENCE-ID" {
                    if let Some(p) = ical::parse_line(&block[j]) {
                        block[j] = shift_values(&p, shift);
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn delete_occurrence(ics: &str, rid: &str) -> Result<String> {
    let mut doc = Doc::parse(ics);
    let m = doc.master().ok_or_else(|| anyhow::anyhow!("The series of this event was not found"))?;
    for i in doc.instances_of(rid).into_iter().rev() {
        doc.items.remove(i);
    }
    let m = if m < doc.items.len() { m } else { doc.master().unwrap_or(m) };
    let block = doc.block_mut(m);
    let sequence: u32 = get(block, "SEQUENCE").and_then(|p| p.value.trim().parse().ok()).unwrap_or(0);
    remove(block, &["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"]);
    let now = utc_text(&Utc::now());
    push(
        block,
        [format!("EXDATE{rid}"), format!("DTSTAMP:{now}"), format!("LAST-MODIFIED:{now}"), format!("SEQUENCE:{}", sequence + 1)],
    );
    Ok(doc.render())
}

pub fn vtimezone(tz: Tz, id: &str, year: i32) -> Vec<String> {
    use chrono::{Datelike, Offset};
    let offset = |t: DateTime<Utc>| t.with_timezone(&tz).offset().fix().local_minus_utc();
    let fmt_off = |s: i32| format!("{}{:02}{:02}", if s < 0 { '-' } else { '+' }, s.abs() / 3600, s.abs() % 3600 / 60);
    let Some(mut t) = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single() else { return Vec::new() };
    let end = t + Duration::days(366);
    let mut prev = offset(t);
    let mut transitions = Vec::new();
    while t < end {
        let next = t + Duration::hours(1);
        let o = offset(next);
        if o != prev {
            transitions.push((next, prev, o));
            prev = o;
        }
        t = next;
    }
    let mut lines = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{id}")];
    if transitions.is_empty() {
        lines.extend([
            "BEGIN:STANDARD".into(),
            "DTSTART:19700101T000000".into(),
            format!("TZOFFSETFROM:{}", fmt_off(prev)),
            format!("TZOFFSETTO:{}", fmt_off(prev)),
            "END:STANDARD".into(),
        ]);
    }
    for (at, from, to) in transitions {
        let local = (at + Duration::seconds(from as i64)).naive_utc();
        let kind = if to > from { "DAYLIGHT" } else { "STANDARD" };
        let next_month = if local.month() == 12 {
            chrono::NaiveDate::from_ymd_opt(local.year() + 1, 1, 1)
        } else {
            chrono::NaiveDate::from_ymd_opt(local.year(), local.month() + 1, 1)
        };
        let days_in_month = next_month.map(|d| d.pred_opt().map(|p| p.day()).unwrap_or(28)).unwrap_or(28);
        let nth = if local.day() + 7 > days_in_month { -1 } else { ((local.day() - 1) / 7 + 1) as i32 };
        let wd = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][local.weekday().num_days_from_monday() as usize];
        lines.extend([
            format!("BEGIN:{kind}"),
            format!("DTSTART:{}", local_text(&local)),
            format!("RRULE:FREQ=YEARLY;BYMONTH={};BYDAY={nth}{wd}", local.month()),
            format!("TZOFFSETFROM:{}", fmt_off(from)),
            format!("TZOFFSETTO:{}", fmt_off(to)),
            format!("END:{kind}"),
        ]);
    }
    lines.push("END:VTIMEZONE".into());
    lines
}

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

pub fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut width = 0;
    for c in line.chars() {
        let len = c.len_utf8();
        if width + len > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += len;
    }
    out
}
