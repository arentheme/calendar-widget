use crate::i18n::Lang;

pub struct Country {
    pub code: &'static str,
    pub locale: &'static str,
    feed: &'static str,
    langs: &'static [&'static str],
    pub english: &'static str,
}

const fn c(code: &'static str, locale: &'static str, feed: &'static str, langs: &'static [&'static str], english: &'static str) -> Country {
    Country { code, locale, feed, langs, english }
}

pub const COUNTRIES: &[Country] = &[
    c("AL", "sq-AL", "al", &[], "Albania"),
    c("AM", "hy-AM", "am", &[], "Armenia"),
    c("AU", "en-AU", "australian", &[], "Australia"),
    c("AT", "de-AT", "austrian", &["de"], "Austria"),
    c("AZ", "az-Latn-AZ", "az", &[], "Azerbaijan"),
    c("BY", "be-BY", "by", &["be", "ru"], "Belarus"),
    c("BE", "nl-BE", "be", &["nl", "fr", "de"], "Belgium"),
    c("BA", "bs-Latn-BA", "ba", &["hr"], "Bosnia and Herzegovina"),
    c("BR", "pt-BR", "brazilian", &["pt"], "Brazil"),
    c("BG", "bg-BG", "bulgarian", &["bg"], "Bulgaria"),
    c("CA", "en-CA", "canadian", &["fr"], "Canada"),
    c("CN", "zh-CN", "china", &["zh-cn"], "China"),
    c("HR", "hr-HR", "croatian", &["hr"], "Croatia"),
    c("CY", "el-CY", "cy", &["el", "tr"], "Cyprus"),
    c("CZ", "cs-CZ", "czech", &["cs"], "Czechia"),
    c("DK", "da-DK", "danish", &["da"], "Denmark"),
    c("EE", "et-EE", "ee", &["et"], "Estonia"),
    c("FI", "fi-FI", "finnish", &["fi", "sv"], "Finland"),
    c("FR", "fr-FR", "french", &["fr"], "France"),
    c("GE", "ka-GE", "ge", &[], "Georgia"),
    c("DE", "de-DE", "german", &["de"], "Germany"),
    c("GR", "el-GR", "greek", &["el"], "Greece"),
    c("HU", "hu-HU", "hungarian", &["hu"], "Hungary"),
    c("IS", "is-IS", "is", &[], "Iceland"),
    c("IN", "en-IN", "indian", &[], "India"),
    c("IE", "en-IE", "irish", &[], "Ireland"),
    c("IT", "it-IT", "italian", &["it"], "Italy"),
    c("JP", "ja-JP", "japanese", &[], "Japan"),
    c("KZ", "kk-KZ", "kz", &["ru"], "Kazakhstan"),
    c("LV", "lv-LV", "latvian", &["lv"], "Latvia"),
    c("LT", "lt-LT", "lithuanian", &["lt"], "Lithuania"),
    c("LU", "lb-LU", "lu", &["fr", "de"], "Luxembourg"),
    c("MT", "mt-MT", "mt", &[], "Malta"),
    c("MX", "es-MX", "mexican", &["es"], "Mexico"),
    c("MD", "ro-MD", "md", &["ro"], "Moldova"),
    c("ME", "sr-Latn-ME", "me", &[], "Montenegro"),
    c("NL", "nl-NL", "dutch", &["nl"], "Netherlands"),
    c("NZ", "en-NZ", "new_zealand", &[], "New Zealand"),
    c("MK", "mk-MK", "mk", &[], "North Macedonia"),
    c("NO", "nb-NO", "norwegian", &["no"], "Norway"),
    c("PL", "pl-PL", "polish", &["pl"], "Poland"),
    c("PT", "pt-PT", "portuguese", &["pt"], "Portugal"),
    c("RO", "ro-RO", "romanian", &["ro"], "Romania"),
    c("RU", "ru-RU", "russian", &["ru"], "Russia"),
    c("RS", "sr-Latn-RS", "rs", &[], "Serbia"),
    c("SK", "sk-SK", "slovak", &["sk"], "Slovakia"),
    c("SI", "sl-SI", "slovenian", &["sl"], "Slovenia"),
    c("KR", "ko-KR", "south_korea", &[], "South Korea"),
    c("ES", "es-ES", "spain", &["es"], "Spain"),
    c("SE", "sv-SE", "swedish", &["sv"], "Sweden"),
    c("CH", "de-CH", "ch", &["de", "fr", "it"], "Switzerland"),
    c("TR", "tr-TR", "turkish", &["tr"], "Turkey"),
    c("UA", "uk-UA", "ukrainian", &["uk", "ru"], "Ukraine"),
    c("GB", "en-GB", "uk", &[], "United Kingdom"),
    c("US", "en-US", "usa", &["es"], "United States"),
];

fn google_lang(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::De => "de",
        Lang::Pl => "pl",
        Lang::Fr => "fr",
        Lang::Es => "es",
        Lang::Ru => "ru",
        Lang::Uk => "uk",
        Lang::Be => "be",
        Lang::Zh => "zh-cn",
        Lang::It => "it",
        Lang::Pt => "pt",
        Lang::Nl => "nl",
        Lang::Sv => "sv",
        Lang::Da => "da",
        Lang::Nb => "no",
        Lang::Fi => "fi",
        Lang::Cs => "cs",
        Lang::Sk => "sk",
        Lang::Hu => "hu",
        Lang::Ro => "ro",
        Lang::Bg => "bg",
        Lang::El => "el",
        Lang::Hr => "hr",
        Lang::Sr => "sr",
        Lang::Sl => "sl",
        Lang::Lt => "lt",
        Lang::Lv => "lv",
        Lang::Et => "et",
        Lang::Tr => "tr",
    }
}

impl Country {
    pub fn url(&self, lang: Lang) -> String {
        let code = google_lang(lang);
        let code = if self.langs.contains(&code) { code } else { "en" };
        format!("https://calendar.google.com/calendar/ical/{code}.{}%23holiday%40group.v.calendar.google.com/public/basic.ics", self.feed)
    }

    pub fn name(&self) -> String {
        crate::platform::country_name(self.locale).unwrap_or_else(|| self.english.to_string())
    }
}

pub fn is_holiday_feed(url: &str) -> bool {
    url.contains("%23holiday%40group.v.calendar.google.com") || url.contains("#holiday@group.v.calendar.google.com")
}

pub fn default_country() -> Option<&'static Country> {
    let region = crate::platform::user_region()?;
    COUNTRIES.iter().find(|c| c.code == region)
}
