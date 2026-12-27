use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchRange {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl FetchRange {
    pub fn from_local_days(first: NaiveDate, last: NaiveDate) -> Self {
        Self {
            start: local_midnight_utc(first),
            end: local_midnight_utc(last + Duration::days(1)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum When {
    AllDay { start: NaiveDate, end: NaiveDate },
    Timed { start: DateTime<Utc>, end: DateTime<Utc> },
}

impl When {
    pub fn local_days(&self) -> (NaiveDate, NaiveDate) {
        match self {
            When::AllDay { start, end } => {
                let last = (*end - Duration::days(1)).max(*start);
                (*start, last)
            }
            When::Timed { start, end } => {
                let s = start.with_timezone(&Local);
                let e = end.with_timezone(&Local);
                let first = s.date_naive();
                let mut last = e.date_naive();
                if e > s && e.time() == NaiveTime::MIN && last > first {
                    last = last.pred_opt().unwrap_or(last);
                }
                (first, last.max(first))
            }
        }
    }

    pub fn overlaps(&self, r: &FetchRange) -> bool {
        match self {
            When::AllDay { start, end } => {
                let rs = r.start.with_timezone(&Local).date_naive();
                let re = r.end.with_timezone(&Local).date_naive();
                *end > rs && *start <= re
            }
            When::Timed { start, end } => {
                *start < r.end && (*end > r.start || (*end == *start && *start >= r.start))
            }
        }
    }

    pub fn sort_instant(&self) -> DateTime<Utc> {
        match self {
            When::AllDay { start, .. } => local_midnight_utc(*start),
            When::Timed { start, .. } => *start,
        }
    }

    pub fn is_all_day(&self) -> bool {
        matches!(self, When::AllDay { .. })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub account_id: String,
    pub calendar_id: String,
    pub title: String,
    pub location: String,
    #[serde(default)]
    pub description: String,
    pub when: When,
    pub join_url: Option<String>,
    pub web_url: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub recurring: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurrence_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rrule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alarms: Vec<i64>,
}

impl Event {
    pub fn alarm_instants(&self) -> impl Iterator<Item = DateTime<Utc>> + '_ {
        let start = self.when.sort_instant();
        self.alarms.iter().map(move |m| start - Duration::minutes(*m))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alarm {
    #[default]
    None,
    Before(i64),
    Unchanged,
}

impl Alarm {
    pub const TIMED: [i64; 10] = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080];
    pub const ALL_DAY: [i64; 3] = [900, 2340, 9540];

    pub fn from_alarms(alarms: &[i64]) -> Alarm {
        match alarms {
            [] => Alarm::None,
            [m] => Alarm::Before(*m),
            _ => Alarm::Unchanged,
        }
    }

    pub fn minutes(self) -> Option<i64> {
        match self {
            Alarm::Before(m) => Some(m),
            _ => None,
        }
    }

    pub fn preview(self, current: &[i64]) -> Vec<i64> {
        match self {
            Alarm::None => Vec::new(),
            Alarm::Before(m) => vec![m],
            Alarm::Unchanged => current.to_vec(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
    Unchanged,
}

impl Repeat {
    pub const CHOICES: [Repeat; 6] = [Repeat::None, Repeat::Daily, Repeat::Weekdays, Repeat::Weekly, Repeat::Monthly, Repeat::Yearly];

    pub fn rrule(self) -> Option<&'static str> {
        Some(match self {
            Repeat::Daily => "FREQ=DAILY",
            Repeat::Weekdays => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            Repeat::Weekly => "FREQ=WEEKLY",
            Repeat::Monthly => "FREQ=MONTHLY",
            Repeat::Yearly => "FREQ=YEARLY",
            Repeat::None | Repeat::Unchanged => return None,
        })
    }

    pub fn from_rrule(rule: &str) -> Repeat {
        let mut freq = "";
        let mut byday = String::new();
        for part in rule.split(';').filter(|p| !p.trim().is_empty()) {
            let Some((k, v)) = part.split_once('=') else { return Repeat::Unchanged };
            let (k, v) = (k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase());
            match k.as_str() {
                "FREQ" => freq = match v.as_str() {
                    "DAILY" => "D",
                    "WEEKLY" => "W",
                    "MONTHLY" => "M",
                    "YEARLY" => "Y",
                    _ => return Repeat::Unchanged,
                },
                "INTERVAL" if v == "1" => {}
                "WKST" => {}
                "BYDAY" => byday = v,
                "BYMONTHDAY" | "BYMONTH" if !v.contains(',') => {}
                _ => return Repeat::Unchanged,
            }
        }
        match (freq, byday.as_str()) {
            ("D", "") => Repeat::Daily,
            ("W", "MO,TU,WE,TH,FR") => Repeat::Weekdays,
            ("W", d) if !d.contains(',') => Repeat::Weekly,
            ("M", "") => Repeat::Monthly,
            ("Y", "") => Repeat::Yearly,
            _ => Repeat::Unchanged,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    One,
    All,
}

pub fn local_midnight_utc(d: NaiveDate) -> DateTime<Utc> {
    let naive = d.and_time(NaiveTime::MIN);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&naive))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meeting {
    None,
    Native,
    Link(String),
}

#[derive(Clone, Debug)]
pub struct NewEvent {
    pub calendar_id: String,
    pub title: String,
    pub location: String,
    pub description: String,
    pub when: When,
    pub meeting: Meeting,
    pub repeat: Repeat,
    pub alarm: Alarm,
}

impl NewEvent {
    pub fn preview(&self, account_id: &str) -> Event {
        let (location, description) = self.location_and_description();
        let join_url = find_meeting_url(&[&location, &description]);
        Event {
            id: format!("local:{}", crate::providers::random_id()),
            account_id: account_id.to_string(),
            calendar_id: self.calendar_id.clone(),
            title: self.title.clone(),
            location,
            description,
            when: self.when.clone(),
            join_url,
            web_url: None,
            source: None,
            recurring: self.repeat.rrule().is_some(),
            recurrence_id: None,
            rrule: self.repeat.rrule().map(str::to_owned),
            series_id: None,
            alarms: self.alarm.preview(&[]),
        }
    }

    pub fn location_and_description(&self) -> (String, String) {
        match &self.meeting {
            Meeting::Link(url) => {
                let location = if self.location.trim().is_empty() { url.clone() } else { self.location.clone() };
                let description = if self.description.trim().is_empty() {
                    url.clone()
                } else {
                    format!("{}\n\n{url}", self.description.trim_end())
                };
                (location, description)
            }
            _ => (self.location.clone(), self.description.clone()),
        }
    }
}

static EXTRA_MEETING_HOSTS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub fn normalize_host(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let s = s.trim_start_matches("https://").trim_start_matches("http://");
    s.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

pub fn set_extra_meeting_hosts(hosts: Vec<String>) {
    if let Ok(mut h) = EXTRA_MEETING_HOSTS.write() {
        *h = hosts.iter().map(|s| normalize_host(s)).filter(|s| !s.is_empty()).collect();
    }
}

pub fn is_meeting_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    let host = lower.trim_start_matches("https://").trim_start_matches("http://").split(['/', '?', '#']).next().unwrap_or("");
    MEETING_HOSTS.iter().any(|h| lower.contains(h))
        || EXTRA_MEETING_HOSTS.read().map(|hs| hs.iter().any(|h| host == h || host.ends_with(&format!(".{h}")))).unwrap_or(false)
}

const MEETING_HOSTS: &[&str] = &[
    "teams.microsoft.com/",
    "teams.live.com/",
    "zoom.us/",
    "meet.google.com/",
    "webex.com/",
    "gotomeeting.com/",
    "meet.goto.com/",
    "meet.jit.si/",
    "whereby.com/",
    "chime.aws/",
    "skype.com/",
];

pub fn find_meeting_url(texts: &[&str]) -> Option<String> {
    for text in texts {
        let mut rest = *text;
        while let Some(pos) = rest.find("https://") {
            let tail = &rest[pos..];
            let end = tail
                .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '|'))
                .unwrap_or(tail.len());
            let url = tail[..end].trim_end_matches(['.', ',', ';', ')', ']']);
            if is_meeting_url(url) {
                return Some(url.to_string());
            }
            rest = &tail[end.max(8)..];
        }
    }
    None
}
