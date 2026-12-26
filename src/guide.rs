use std::path::PathBuf;

pub const FILE_NAME: &str = "README.pdf";

pub fn ensure() -> Option<PathBuf> {
    let path = crate::config::dir().join(FILE_NAME);
    let pdf = render(&content());
    if std::fs::read(&path).ok().as_deref() != Some(pdf.as_slice()) {
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, &pdf).ok()?;
    }
    Some(path)
}

pub fn open() {
    if let Some(path) = ensure() {
        crate::platform::open_url(&path.display().to_string());
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Regular,
    Bold,
    Mono,
}

struct Run {
    text: &'static str,
    font: Font,
    link: Option<&'static str>,
}

enum Block {
    Title(&'static str),
    Subtitle(&'static str),
    Heading(&'static str),
    Para(Vec<Run>),
    Step(u32, Vec<Run>),
    Note(Vec<Run>),
}

fn t(text: &'static str) -> Run {
    Run { text, font: Font::Regular, link: None }
}
fn b(text: &'static str) -> Run {
    Run { text, font: Font::Bold, link: None }
}
fn m(text: &'static str) -> Run {
    Run { text, font: Font::Mono, link: None }
}
fn link(text: &'static str, url: &'static str) -> Run {
    Run { text, font: Font::Regular, link: Some(url) }
}

fn content() -> Vec<Block> {
    use Block::*;
    vec![
        Title("Calendar Widget"),
        Subtitle("Developer credentials: connecting Google and Microsoft calendars"),
        Para(vec![
            t("Google and Microsoft only let registered apps read calendars. Calendar Widget has no shared registration, \
               so you create your own (free, a few minutes) and paste its IDs into "),
            b("Settings > Developer credentials (OAuth)"),
            t(". CalDAV, iCloud and Internet calendars (ICS) do not need any of this."),
        ]),
        Para(vec![t(
            "Everything stays on your computer: the IDs are saved in the app folder, and sign-in tokens are encrypted \
             with Windows (DPAPI). The app talks directly to Google and Microsoft, there is no server in between.",
        )]),
        Heading("Google Calendar (about 5 minutes)"),
        Step(1, vec![
            t("Open "),
            link("console.cloud.google.com", "https://console.cloud.google.com/"),
            t(" and create a project (any name)."),
        ]),
        Step(2, vec![
            t("Go to "),
            b("APIs & Services > Library"),
            t(", search for "),
            b("Google Calendar API"),
            t(" and click "),
            b("Enable"),
            t("."),
        ]),
        Step(3, vec![
            t("Open the "),
            b("OAuth consent screen"),
            t(" (Google Auth Platform). Choose the audience "),
            b("External"),
            t(", enter an app name and your e-mail address."),
        ]),
        Step(4, vec![
            t("Under "),
            b("Data access"),
            t(", add the scopes "),
            m(".../auth/calendar.readonly"),
            t(" and "),
            m(".../auth/calendar.events"),
            t(" (the second one allows creating events)."),
        ]),
        Step(5, vec![t("Under "), b("Audience > Test users"), t(", add your own Google address.")]),
        Step(6, vec![
            t("Under "),
            b("Clients"),
            t(" (or "),
            b("Credentials"),
            t("), choose "),
            b("Create client > Desktop app"),
            t(". No redirect URI is needed."),
        ]),
        Step(7, vec![
            t("Copy the "),
            b("Client ID"),
            t(" and the "),
            b("Client secret"),
            t(" into the widget. For desktop apps Google does not treat the secret as confidential."),
        ]),
        Note(vec![
            b("Good to know: "),
            t("while the app is in Testing mode, Google signs you out after 7 days. Click "),
            b("Publish app"),
            t(" on the Audience page to avoid that. An unverified app works fine for personal use: at sign-in \
               Google shows a warning once; choose "),
            b("Advanced > Go to (app name)"),
            t("."),
        ]),
        Heading("Microsoft Outlook / Microsoft 365 (about 3 minutes)"),
        Step(1, vec![
            t("Open "),
            link("portal.azure.com", "https://portal.azure.com/"),
            t(" (or "),
            link("entra.microsoft.com", "https://entra.microsoft.com/"),
            t(") and go to "),
            b("Microsoft Entra ID > App registrations > New registration"),
            t("."),
        ]),
        Step(2, vec![
            t("Enter any name. For "),
            b("Supported account types"),
            t(", choose "),
            b("Accounts in any organizational directory and personal Microsoft accounts"),
            t("."),
        ]),
        Step(3, vec![
            t("For "),
            b("Redirect URI"),
            t(", select the platform "),
            b("Public client/native (mobile & desktop)"),
            t(" and enter "),
            m("http://localhost"),
            t("."),
        ]),
        Step(4, vec![
            t("Click "),
            b("Register"),
            t(" and copy the "),
            b("Application (client) ID"),
            t(" into the widget. Microsoft needs no secret."),
        ]),
        Step(5, vec![
            t("Nothing to add under API permissions: the app asks for "),
            m("Calendars.ReadWrite"),
            t(" and "),
            m("User.Read"),
            t(" when you sign in. Work or school accounts may need an administrator to approve the app."),
        ]),
        Heading("In the widget"),
        Step(1, vec![
            t("Open "),
            b("Settings > Developer credentials (OAuth)"),
            t(" and paste the values."),
        ]),
        Step(2, vec![
            t("Go to "),
            b("Settings > Accounts > Add account"),
            t(", choose Google or Outlook and sign in in the browser window that opens."),
        ]),
        Step(3, vec![t(
            "Accounts added with an older version could only read calendars. Remove and add them again once to \
             allow creating events.",
        )]),
        Heading("Troubleshooting"),
        Para(vec![
            b("Google: \"Access blocked\" or \"access_denied\". "),
            t("Your address is not a test user yet (step 5), or the Calendar API is not enabled (step 2)."),
        ]),
        Para(vec![
            b("Microsoft: \"redirect URI mismatch\". "),
            t("The redirect must be exactly "),
            m("http://localhost"),
            t(" under Mobile and desktop applications, not under Web."),
        ]),
        Para(vec![
            b("Microsoft: \"not supported for this account type\". "),
            t("Change Supported account types (step 2) in the registration's Authentication page."),
        ]),
        Para(vec![
            b("Signed out after a week (Google). "),
            t("The app is still in Testing mode; publish it as described above and sign in again."),
        ]),
    ]
}

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 60.0;
const TEXT: [f32; 3] = [0.13, 0.13, 0.13];
const DIM: [f32; 3] = [0.42, 0.42, 0.42];
const ACCENT: [f32; 3] = [0.0, 0.37, 0.72];

struct Frag {
    x: f32,
    y: f32,
    font: Font,
    size: f32,
    color: [f32; 3],
    text: String,
}

#[derive(Default)]
struct Page {
    frags: Vec<Frag>,
    rects: Vec<(f32, f32, f32, f32, [f32; 3])>,
    links: Vec<(f32, f32, f32, f32, &'static str)>,
}

struct Layout {
    pages: Vec<Page>,
    y: f32,
}

impl Layout {
    fn page(&mut self) -> &mut Page {
        self.pages.last_mut().expect("at least one page")
    }

    fn advance(&mut self, h: f32) {
        if self.y - h < MARGIN {
            self.pages.push(Page::default());
            self.y = PAGE_H - MARGIN;
        }
        self.y -= h;
    }

    fn para(&mut self, runs: &[Run], x0: f32, size: f32, color: [f32; 3], bar: Option<[f32; 3]>) -> (usize, f32) {
        let leading = size * 1.45;
        let right = PAGE_W - MARGIN;
        let mut first: Option<(usize, f32)> = None;
        let mut x = right + 1.0;
        for run in runs {
            let mut words = run.text.split(' ').peekable();
            while let Some(word) = words.next() {
                let space = if words.peek().is_some() { width(run.font, size, " ") } else { 0.0 };
                if word.is_empty() {
                    x += space;
                    continue;
                }
                let w = width(run.font, size, word);
                if x + w > right {
                    self.advance(leading);
                    first.get_or_insert((self.pages.len() - 1, self.y));
                    x = x0;
                    if let Some(c) = bar {
                        let y = self.y;
                        self.page().rects.push((x0 - 12.0, y - size * 0.35, 2.5, leading, c));
                    }
                }
                let y = self.y;
                let c = if run.link.is_some() { ACCENT } else { color };
                self.page().frags.push(Frag { x, y, font: run.font, size, color: c, text: word.to_string() });
                if let Some(url) = run.link {
                    self.page().links.push((x, y - 2.0, x + w, y + size, url));
                    self.page().rects.push((x, y - 1.5, w, 0.6, ACCENT));
                }
                x += w + space;
            }
        }
        first.unwrap_or((self.pages.len() - 1, self.y))
    }
}

fn layout(blocks: &[Block]) -> Vec<Page> {
    let mut l = Layout { pages: vec![Page::default()], y: PAGE_H - MARGIN };
    for block in blocks {
        match block {
            Block::Title(s) => {
                l.para(&[b(s)], MARGIN, 24.0, TEXT, None);
            }
            Block::Subtitle(s) => {
                l.advance(4.0);
                l.para(&[t(s)], MARGIN, 13.0, DIM, None);
                l.advance(12.0);
                let y = l.y;
                l.page().rects.push((MARGIN, y, PAGE_W - 2.0 * MARGIN, 1.2, ACCENT));
                l.advance(10.0);
            }
            Block::Heading(s) => {
                l.advance(14.0);
                l.para(&[b(s)], MARGIN, 14.5, ACCENT, None);
                l.advance(4.0);
            }
            Block::Para(runs) => {
                l.para(runs, MARGIN, 10.5, TEXT, None);
                l.advance(6.0);
            }
            Block::Step(n, runs) => {
                let (page, y) = l.para(runs, MARGIN + 20.0, 10.5, TEXT, None);
                l.pages[page].frags.push(Frag {
                    x: MARGIN,
                    y,
                    font: Font::Bold,
                    size: 10.5,
                    color: ACCENT,
                    text: format!("{n}."),
                });
                l.advance(4.0);
            }
            Block::Note(runs) => {
                l.advance(4.0);
                l.para(runs, MARGIN + 14.0, 10.0, DIM, Some([0.75, 0.82, 0.9]));
                l.advance(8.0);
            }
        }
    }
    l.pages
}

fn render(blocks: &[Block]) -> Vec<u8> {
    let pages = layout(blocks);
    let mut objects: Vec<Vec<u8>> = Vec::new();
    let first_page = 7;
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", first_page + 2 * i)).collect();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes());
    for name in ["Helvetica", "Helvetica-Bold", "Courier"] {
        objects.push(
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>").into_bytes(),
        );
    }
    objects.push(b"<< /Title (Calendar Widget - Developer credentials) /Producer (Calendar Widget) >>".to_vec());

    for (i, page) in pages.iter().enumerate() {
        let mut stream = Vec::new();
        for (x, y, w, h, c) in &page.rects {
            stream.extend(format!("{} {} {} rg {x:.2} {y:.2} {w:.2} {h:.2} re f\n", c[0], c[1], c[2]).bytes());
        }
        for f in &page.frags {
            let font = match f.font {
                Font::Regular => "F1",
                Font::Bold => "F2",
                Font::Mono => "F3",
            };
            stream.extend(
                format!("BT /{font} {} Tf {} {} {} rg {:.2} {:.2} Td (", f.size, f.color[0], f.color[1], f.color[2], f.x, f.y)
                    .bytes(),
            );
            stream.extend(escape(&encode(&f.text)));
            stream.extend(b") Tj ET\n");
        }
        let annots: Vec<String> = page
            .links
            .iter()
            .map(|(x0, y0, x1, y1, url)| {
                format!(
                    "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {x1:.2} {y1:.2}] /Border [0 0 0] \
                     /A << /S /URI /URI ({url}) >> >>"
                )
            })
            .collect();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {} 0 R /Annots [{}] >>",
                first_page + 2 * i + 1,
                annots.join(" ")
            )
            .into_bytes(),
        );
        let mut content = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        content.extend(stream);
        content.extend(b"\nendstream");
        objects.push(content);
    }

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(obj);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(
        format!("trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1)
            .bytes(),
    );
    out
}

fn encode(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            ' '..='~' => c as u8,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            _ => b'?',
        })
        .collect()
}

fn escape(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &c in bytes {
        if matches!(c, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(c);
    }
    out
}

fn width(font: Font, size: f32, s: &str) -> f32 {
    let units: u32 = encode(s)
        .iter()
        .map(|&c| match font {
            Font::Mono => 600,
            Font::Regular | Font::Bold => {
                let table = if font == Font::Bold { &HELVETICA_BOLD } else { &HELVETICA };
                match c {
                    32..=126 => table[(c - 32) as usize] as u32,
                    0x92 => 222,
                    0x93 | 0x94 => 333,
                    0x95 => 350,
                    0x96 => 556,
                    0x97 => 1000,
                    _ => 556,
                }
            }
        })
        .sum();
    units as f32 * size / 1000.0
}

#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

#[rustfmt::skip]
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
