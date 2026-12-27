use crate::model::{find_meeting_url, local_midnight_utc, Event, FetchRange, When};
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct Prop {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Prop {
    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }

    pub fn tail(&self) -> String {
        let mut s = String::new();
        for (k, v) in &self.params {
            let quote = v.contains([':', ';', ',']);
            s.push_str(&if quote { format!(";{k}=\"{v}\"") } else { format!(";{k}={v}") });
        }
        s.push(':');
        s.push_str(&self.value);
        s
    }
}

pub fn same_instant(a: &str, b: &str) -> bool {
    let m = |t: &str| parse_line(&format!("X{t}")).as_ref().and_then(moment);
    match (m(a), m(b)) {
        (Some(Moment::Date(x)), Some(Moment::Date(y))) => x == y,
        (Some(Moment::Date(_)), _) | (_, Some(Moment::Date(_))) => false,
        (Some(x), Some(y)) => x.to_utc() == y.to_utc(),
        _ => false,
    }
}

#[derive(Debug, Default)]
pub struct RawEvent {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub description: String,
    pub url: Option<String>,
    pub status: String,
    pub dtstart: Option<Prop>,
    pub dtend: Option<Prop>,
    pub duration: Option<String>,
    pub rrule: Option<String>,
    pub rdates: Vec<Prop>,
    pub exdates: Vec<Prop>,
    pub recurrence_id: Option<Prop>,
    pub alarms: Vec<Prop>,
}

#[derive(Debug, Default)]
pub struct ParsedCalendar {
    pub name: Option<String>,
    pub color: Option<String>,
    pub events: Vec<RawEvent>,
}

pub fn parse(text: &str) -> ParsedCalendar {
    let mut cal = ParsedCalendar::default();
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<RawEvent> = None;
    let mut alarm: Option<(Option<Prop>, String)> = None;

    for line in unfold(text) {
        let Some(prop) = parse_line(&line) else { continue };
        match prop.name.as_str() {
            "BEGIN" => {
                let comp = prop.value.trim().to_ascii_uppercase();
                if comp == "VEVENT" && current.is_none() {
                    current = Some(RawEvent::default());
                }
                if comp == "VALARM" && current.is_some() {
                    alarm = Some((None, String::new()));
                }
                stack.push(comp);
            }
            "END" => {
                let comp = prop.value.trim().to_ascii_uppercase();
                if let Some(pos) = stack.iter().rposition(|c| *c == comp) {
                    stack.truncate(pos);
                }
                if comp == "VALARM" {
                    if let (Some((Some(trigger), action)), Some(ev)) = (alarm.take(), current.as_mut()) {
                        if action != "NONE" && action != "EMAIL" {
                            ev.alarms.push(trigger);
                        }
                    }
                }
                if comp == "VEVENT" {
                    if let Some(ev) = current.take() {
                        cal.events.push(ev);
                    }
                }
            }
            _ => match stack.last().map(String::as_str) {
                Some("VEVENT") => {
                    if let Some(ev) = current.as_mut() {
                        apply_prop(ev, prop);
                    }
                }
                Some("VALARM") => {
                    if let Some(a) = alarm.as_mut() {
                        match prop.name.as_str() {
                            "TRIGGER" => a.0 = Some(prop),
                            "ACTION" => a.1 = prop.value.trim().to_ascii_uppercase(),
                            _ => {}
                        }
                    }
                }
                Some("VCALENDAR") => match prop.name.as_str() {
                    "X-WR-CALNAME" => cal.name = Some(unescape(&prop.value)),
                    "X-APPLE-CALENDAR-COLOR" => cal.color = Some(prop.value.trim().to_string()),
                    _ => {}
                },
                _ => {}
            },
        }
    }
    cal
}

fn apply_prop(ev: &mut RawEvent, p: Prop) {
    match p.name.as_str() {
        "UID" => ev.uid = p.value.trim().to_string(),
        "SUMMARY" => ev.summary = unescape(&p.value),
        "LOCATION" => ev.location = unescape(&p.value),
        "DESCRIPTION" => ev.description = unescape(&p.value),
        "URL" => ev.url = Some(p.value.trim().to_string()),
        "STATUS" => ev.status = p.value.trim().to_ascii_uppercase(),
        "DURATION" => ev.duration = Some(p.value.trim().to_string()),
        "RRULE" => ev.rrule = Some(p.value.trim().to_string()),
        "DTSTART" => ev.dtstart = Some(p),
        "DTEND" => ev.dtend = Some(p),
        "RDATE" => ev.rdates.push(p),
        "EXDATE" => ev.exdates.push(p),
        "RECURRENCE-ID" => ev.recurrence_id = Some(p),
        _ => {}
    }
}

pub fn unfold(text: &str) -> Vec<String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.starts_with([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.push_str(&line[1..]);
                continue;
            }
        }
        if !line.is_empty() {
            out.push(line.to_string());
        }
    }
    out
}

fn split_unquoted(s: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_quotes = false;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c == sep && !in_quotes {
            parts.push(&s[start..i]);
            start = i + c.len_utf8();
        }
    }
    parts.push(&s[start..]);
    parts
}

pub fn parse_line(line: &str) -> Option<Prop> {
    let mut in_quotes = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = split_unquoted(head, ';').into_iter();
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((k.trim().to_ascii_uppercase(), v.trim().trim_matches('"').to_string()))
        })
        .collect();
    Some(Prop { name, params, value: value.to_string() })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moment {
    Date(NaiveDate),
    Utc(DateTime<Utc>),
    Zoned(NaiveDateTime, Tz),
    Floating(NaiveDateTime),
}

impl Moment {
    pub fn to_utc(self) -> DateTime<Utc> {
        match self {
            Moment::Date(d) => local_midnight_utc(d),
            Moment::Utc(t) => t,
            Moment::Zoned(n, tz) => tz
                .from_local_datetime(&n)
                .earliest()
                .map(|t| t.with_timezone(&Utc))
                .unwrap_or_else(|| Utc.from_utc_datetime(&n)),
            Moment::Floating(n) => local_to_utc(n),
        }
    }

    fn same_zone(self, n: NaiveDateTime) -> DateTime<Utc> {
        match self {
            Moment::Zoned(_, tz) => Moment::Zoned(n, tz).to_utc(),
            Moment::Floating(_) => local_to_utc(n),
            Moment::Date(_) | Moment::Utc(_) => Utc.from_utc_datetime(&n),
        }
    }
}

fn local_to_utc(n: NaiveDateTime) -> DateTime<Utc> {
    Local
        .from_local_datetime(&n)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&n))
}

fn parse_value(value: &str, tzid: Option<&str>, is_date: bool) -> Option<Moment> {
    let v = value.trim();
    if is_date || v.len() == 8 {
        return NaiveDate::parse_from_str(&v[..8.min(v.len())], "%Y%m%d").ok().map(Moment::Date);
    }
    if let Some(s) = v.strip_suffix(['Z', 'z']) {
        let n = NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok()?;
        return Some(Moment::Utc(Utc.from_utc_datetime(&n)));
    }
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    Some(match tzid.and_then(resolve_tz) {
        Some(tz) => Moment::Zoned(n, tz),
        None => Moment::Floating(n),
    })
}

fn moments(p: &Prop) -> Vec<Moment> {
    let is_date = p.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    let tzid = p.param("TZID");
    p.value.split(',').filter_map(|v| parse_value(v, tzid, is_date)).collect()
}

pub fn moment(p: &Prop) -> Option<Moment> {
    moments(p).into_iter().next()
}

pub fn resolve_tz(name: &str) -> Option<Tz> {
    let n = name.trim().trim_matches('"');
    if let Ok(tz) = n.parse::<Tz>() {
        return Some(tz);
    }
    let segs: Vec<&str> = n.split('/').filter(|s| !s.is_empty()).collect();
    for k in (1..=segs.len().min(3)).rev() {
        if let Ok(tz) = segs[segs.len() - k..].join("/").parse::<Tz>() {
            return Some(tz);
        }
    }
    WINDOWS_ZONES
        .iter()
        .find(|(win, _)| win.eq_ignore_ascii_case(n))
        .and_then(|(_, iana)| iana.parse().ok())
}

#[rustfmt::skip]
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("UTC", "UTC"), ("Coordinated Universal Time", "UTC"),
    ("GMT Standard Time", "Europe/London"), ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"), ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"), ("Romance Standard Time", "Europe/Paris"),
    ("E. Europe Standard Time", "Europe/Chisinau"), ("FLE Standard Time", "Europe/Kiev"),
    ("GTB Standard Time", "Europe/Bucharest"), ("Russian Standard Time", "Europe/Moscow"),
    ("Belarus Standard Time", "Europe/Minsk"), ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Turkey Standard Time", "Europe/Istanbul"), ("Israel Standard Time", "Asia/Jerusalem"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"), ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("China Standard Time", "Asia/Shanghai"), ("Taipei Standard Time", "Asia/Taipei"),
    ("Tokyo Standard Time", "Asia/Tokyo"), ("Korea Standard Time", "Asia/Seoul"),
    ("India Standard Time", "Asia/Kolkata"), ("Singapore Standard Time", "Asia/Singapore"),
    ("SE Asia Standard Time", "Asia/Bangkok"), ("Arabian Standard Time", "Asia/Dubai"),
    ("Arab Standard Time", "Asia/Riyadh"), ("Egypt Standard Time", "Africa/Cairo"),
    ("South Africa Standard Time", "Africa/Johannesburg"), ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("AUS Eastern Standard Time", "Australia/Sydney"), ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Eastern Standard Time", "America/New_York"), ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"), ("US Mountain Standard Time", "America/Phoenix"),
    ("Pacific Standard Time", "America/Los_Angeles"), ("Alaskan Standard Time", "America/Anchorage"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"), ("Atlantic Standard Time", "America/Halifax"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"), ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"), ("SA Pacific Standard Time", "America/Bogota"),
];

fn parse_duration(s: &str) -> Option<Duration> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut num = String::new();
    for c in s.chars() {
        match c {
            '0'..='9' => num.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match c {
                    'W' => Duration::weeks(n),
                    'D' => Duration::days(n),
                    'H' => Duration::hours(n),
                    'M' => Duration::minutes(n),
                    _ => Duration::seconds(n),
                };
            }
            _ => return None,
        }
    }
    Some(if neg { -total } else { total })
}

pub fn expand(cal: &ParsedCalendar, range: &FetchRange, account_id: &str, calendar_id: &str) -> Vec<Event> {
    let mut overridden: HashMap<&str, Vec<&RawEvent>> = HashMap::new();
    for ev in cal.events.iter().filter(|e| e.recurrence_id.is_some()) {
        overridden.entry(ev.uid.as_str()).or_default().push(ev);
    }

    let mut out = Vec::new();
    for ev in &cal.events {
        let Some(start) = ev.dtstart.as_ref().and_then(moment) else { continue };
        let cancelled = ev.status == "CANCELLED";
        let dur = event_duration(ev, start);

        if let Some(rid) = &ev.recurrence_id {
            if !cancelled {
                push_if_visible(&mut out, ev, start, dur, range, account_id, calendar_id, Some(rid.tail()));
            }
            continue;
        }
        if cancelled {
            continue;
        }

        let mut skip_instants = HashSet::new();
        let mut skip_dates = HashSet::new();
        let exceptions = ev.exdates.iter().flat_map(moments).chain(
            overridden
                .get(ev.uid.as_str())
                .into_iter()
                .flatten()
                .filter_map(|o| o.recurrence_id.as_ref().and_then(moment)),
        );
        for m in exceptions {
            match m {
                Moment::Date(d) => {
                    skip_dates.insert(d);
                }
                other => {
                    skip_instants.insert(other.to_utc().timestamp());
                }
            }
        }

        let mut starts = match &ev.rrule {
            Some(rule) => {
                let from = range.start - dur - Duration::days(1);
                occurrences(start, rule, from, range.end).unwrap_or_else(|_| vec![start])
            }
            None => vec![start],
        };
        starts.extend(ev.rdates.iter().flat_map(moments));

        for s in starts {
            let excluded = match s {
                Moment::Date(d) => skip_dates.contains(&d),
                other => {
                    let utc = other.to_utc();
                    skip_instants.contains(&utc.timestamp())
                        || skip_dates.contains(&utc.with_timezone(&Local).date_naive())
                }
            };
            if !excluded {
                let rid = (ev.rrule.is_some() || !ev.rdates.is_empty()).then(|| occurrence_id(ev, start, s));
                push_if_visible(&mut out, ev, s, dur, range, account_id, calendar_id, rid);
            }
        }
    }
    let rules: HashMap<&str, &String> =
        cal.events.iter().filter(|e| e.recurrence_id.is_none()).filter_map(|e| Some((e.uid.as_str(), e.rrule.as_ref()?))).collect();
    for e in out.iter_mut().filter(|e| e.rrule.is_none() && e.recurrence_id.is_some()) {
        let uid = e.id.rsplit_once('@').map(|(u, _)| u).unwrap_or("");
        e.rrule = rules.get(uid).map(|r| (*r).clone());
    }
    out
}

fn event_duration(ev: &RawEvent, start: Moment) -> Duration {
    if let Some(end) = ev.dtend.as_ref().and_then(moment) {
        let d = match (start, end) {
            (Moment::Date(s), Moment::Date(e)) => Duration::days((e - s).num_days()),
            (s, e) => e.to_utc() - s.to_utc(),
        };
        return d.max(Duration::zero());
    }
    if let Some(d) = ev.duration.as_deref().and_then(parse_duration) {
        return d.max(Duration::zero());
    }
    match start {
        Moment::Date(_) => Duration::days(1),
        _ => Duration::zero(),
    }
}

fn occurrence_id(ev: &RawEvent, first: Moment, s: Moment) -> String {
    let tzid = ev.dtstart.as_ref().and_then(|p| p.param("TZID")).map(str::to_owned);
    match (s, first) {
        (Moment::Date(d), _) => format!(";VALUE=DATE:{}", d.format("%Y%m%d")),
        (s, Moment::Zoned(_, tz)) => {
            let local = s.to_utc().with_timezone(&tz).naive_local();
            let id = tzid.unwrap_or_else(|| tz.name().to_string());
            let quote = id.contains([':', ';', ',']);
            let id = if quote { format!("\"{id}\"") } else { id };
            format!(";TZID={id}:{}", local.format("%Y%m%dT%H%M%S"))
        }
        (s, Moment::Floating(_)) => format!(":{}", s.to_utc().with_timezone(&Local).naive_local().format("%Y%m%dT%H%M%S")),
        (s, _) => format!(":{}", s.to_utc().format("%Y%m%dT%H%M%SZ")),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_if_visible(
    out: &mut Vec<Event>,
    ev: &RawEvent,
    start: Moment,
    dur: Duration,
    range: &FetchRange,
    account_id: &str,
    calendar_id: &str,
    recurrence_id: Option<String>,
) {
    let when = match start {
        Moment::Date(d) => When::AllDay { start: d, end: d + Duration::days(dur.num_days().max(1)) },
        other => {
            let s = other.to_utc();
            When::Timed { start: s, end: s + dur }
        }
    };
    if !when.overlaps(range) {
        return;
    }
    let join_url = find_meeting_url(&[&ev.location, &ev.description, ev.url.as_deref().unwrap_or("")]);
    out.push(Event {
        id: format!("{}@{}", ev.uid, when.sort_instant().timestamp()),
        account_id: account_id.to_string(),
        calendar_id: calendar_id.to_string(),
        title: ev.summary.clone(),
        location: ev.location.clone(),
        description: ev.description.clone(),
        when,
        join_url,
        web_url: ev.url.clone().filter(|u| u.starts_with("http")),
        source: None,
        recurring: ev.rrule.is_some() || ev.recurrence_id.is_some() || !ev.rdates.is_empty(),
        recurrence_id,
        rrule: ev.rrule.clone(),
        series_id: None,
        alarms: alarm_minutes(ev, start, dur),
    });
}

fn alarm_minutes(ev: &RawEvent, start: Moment, dur: Duration) -> Vec<i64> {
    let begin = start.to_utc();
    let mut out: Vec<i64> = ev
        .alarms
        .iter()
        .filter_map(|t| {
            let absolute = t.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME"));
            if absolute {
                if ev.rrule.is_some() {
                    return None;
                }
                let at = moment(t)?.to_utc();
                if at.timestamp() < 946_684_800 {
                    return None;
                }
                return Some((begin - at).num_minutes());
            }
            let offset = parse_duration(&t.value)?;
            let from_end = t.param("RELATED").is_some_and(|v| v.eq_ignore_ascii_case("END"));
            let offset = if from_end { offset + dur } else { offset };
            Some(-offset.num_minutes())
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn occurrences(start: Moment, rule: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> anyhow::Result<Vec<Moment>> {
    const FMT_UTC: &str = "%Y%m%dT%H%M%SZ";
    let dtstart = match start {
        Moment::Date(d) => format!("DTSTART:{}T000000Z", d.format("%Y%m%d")),
        Moment::Utc(t) => format!("DTSTART:{}", t.format(FMT_UTC)),
        Moment::Zoned(n, tz) => format!("DTSTART;TZID={}:{}", tz.name(), n.format("%Y%m%dT%H%M%S")),
        Moment::Floating(_) => format!("DTSTART:{}", start.to_utc().format(FMT_UTC)),
    };

    let rule = rule
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|part| match part.split_once('=') {
            Some((k, v)) if k.trim().eq_ignore_ascii_case("UNTIL") => {
                format!("UNTIL={}", until_utc(v.trim(), start).format(FMT_UTC))
            }
            _ => part.trim().to_string(),
        })
        .collect::<Vec<_>>()
        .join(";");

    let set: rrule::RRuleSet = format!("{dtstart}\nRRULE:{rule}").parse()?;
    let result = set
        .after(from.with_timezone(&rrule::Tz::UTC))
        .before(to.with_timezone(&rrule::Tz::UTC))
        .all(2000);
    Ok(result
        .dates
        .into_iter()
        .map(|d| {
            let utc = d.with_timezone(&Utc);
            match start {
                Moment::Date(_) => Moment::Date(utc.date_naive()),
                _ => Moment::Utc(utc),
            }
        })
        .collect())
}

fn until_utc(v: &str, start: Moment) -> DateTime<Utc> {
    if let Some(s) = v.strip_suffix(['Z', 'z']) {
        if let Ok(n) = NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S") {
            return Utc.from_utc_datetime(&n);
        }
    }
    if let Ok(n) = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S") {
        return start.same_zone(n);
    }
    if let Ok(d) = NaiveDate::parse_from_str(&v[..8.min(v.len())], "%Y%m%d") {
        return start.same_zone(d.and_time(NaiveTime::from_hms_opt(23, 59, 59).unwrap_or(NaiveTime::MIN)));
    }
    DateTime::<Utc>::MAX_UTC
}
