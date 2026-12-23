use chrono::{Locale, NaiveDate as Date};
use fluent_bundle::{FluentBundle, FluentResource};
use std::cell::OnceCell;

macro_rules! languages {
    ($($lang:literal),*) => { [$(($lang,include_str!(concat!("../locales/",$lang,".ftl")))),*] };
}
const FILES: [(&str, &str); 10] = languages!(
    "pt-BR", "pt-PT", "en", "es", "fr", "it", "de", "ja", "ko", "zh-Hans"
);
thread_local! {
    static BUNDLES: [OnceCell<FluentBundle<FluentResource>>;10] = const { [const { OnceCell::new() };10] };
}

#[derive(Clone, Copy)]
pub struct Lang(pub i32);

fn language_index(tag: &str) -> Option<i32> {
    let tag = tag.replace('_', "-").to_ascii_lowercase();
    match tag.split('-').next()? {
        "pt" => Some(i32::from(tag.split('-').skip(1).any(|part| part == "pt"))),
        code => FILES
            .iter()
            .position(|(id, _)| id.split('-').next() == Some(code))
            .map(|i| i as i32),
    }
}

impl Lang {
    pub fn resolve(choice: i32) -> Self {
        static SYSTEM: std::sync::LazyLock<i32> = std::sync::LazyLock::new(|| {
            sys_locale::get_locales()
                .find_map(|tag| language_index(&tag))
                .unwrap_or(0)
        });
        Self(if choice == 10 {
            *SYSTEM
        } else {
            choice.clamp(0, 9)
        })
    }

    pub fn t(self, key: &str) -> String {
        let i = self.0 as usize;
        BUNDLES.with(|bundles| {
            let bundle = bundles[i].get_or_init(|| {
                let (tag, source) = FILES[i];
                let mut b = FluentBundle::new(vec![tag.parse().unwrap()]);
                b.add_resource(FluentResource::try_new(source.into()).unwrap())
                    .unwrap();
                b
            });
            let Some(value) = bundle.get_message(key).and_then(|m| m.value()) else {
                return String::new();
            };
            bundle.format_pattern(value, None, &mut vec![]).into_owned()
        })
    }

    pub fn decimal(self) -> char {
        if matches!(self.0, 2 | 7..=9) {
            '.'
        } else {
            ','
        }
    }
    pub fn input(self, cents: i64) -> String {
        format!("{}{}{:02}", cents / 100, self.decimal(), cents % 100)
    }
    pub fn money(self, cents: impl Into<i128>) -> String {
        let cents = cents.into();
        let sign = if cents < 0 { "-" } else { "" };
        let n = cents.unsigned_abs();
        let digits = (n / 100).to_string();
        let group = match self.0 {
            1 | 4 => '\u{202f}',
            2 | 7..=9 => ',',
            _ => '.',
        };
        let mut s = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                s.push(group)
            }
            s.push(c);
        }
        let value = format!("{s}{}{:02}", self.decimal(), n % 100);
        match self.0 {
            1 | 3..=6 => format!("{sign}{value} R$"),
            _ => format!("{sign}R$ {value}"),
        }
    }
    pub fn percent(self, hundredths: i128) -> String {
        format!(
            "{}{}{:02}{}%",
            hundredths / 100,
            self.decimal(),
            hundredths % 100,
            if matches!(self.0, 3 | 4 | 6) { " " } else { "" }
        )
    }
    pub fn date_format(self) -> &'static str {
        match self.0 {
            1 => "%d-%m-%Y",
            2 => "%m/%d/%Y",
            6 => "%d.%m.%Y",
            7 | 9 => "%Y/%m/%d",
            8 => "%Y.%m.%d",
            _ => "%d/%m/%Y",
        }
    }
    pub fn date(self, d: Date) -> String {
        d.format(self.date_format()).to_string()
    }
    pub fn month(self, d: Date) -> String {
        let loc = [
            Locale::pt_BR,
            Locale::pt_PT,
            Locale::en_US,
            Locale::es_ES,
            Locale::fr_FR,
            Locale::it_IT,
            Locale::de_DE,
            Locale::ja_JP,
            Locale::ko_KR,
            Locale::zh_CN,
        ][self.0 as usize];
        let fmt = match self.0 {
            7 | 9 => "%Y年%-m月",
            8 => "%Y년 %-m월",
            _ => "%B %Y",
        };
        let label = d.format_localized(fmt, loc).to_string();
        let mut chars = label.chars();
        format!("{}{}", chars.next().unwrap().to_uppercase(), chars.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_messages_and_formats() {
        for i in 0..10 {
            let l = Lang(i);
            for line in FILES[0].1.lines() {
                assert!(!l.t(line.split_once(" = ").unwrap().0).is_empty());
            }
            let d = Date::from_ymd_opt(2028, 2, 29).unwrap();
            assert_eq!(
                Date::parse_from_str(&l.date(d), l.date_format()).unwrap(),
                d
            );
            assert!(l.month(d).contains("2028"));
        }
        assert_eq!(Lang(0).money(-123456), "-R$ 1.234,56");
        assert_eq!(Lang(2).money(123456), "R$ 1,234.56");
    }
}

#[test]
fn language_tags() {
    for (i, (tag, _)) in FILES.iter().enumerate() {
        assert_eq!(language_index(tag), Some(i as i32));
    }
    assert_eq!(language_index("pt_PT"), Some(1));
    assert_eq!(language_index("en-US"), Some(2));
    assert_eq!(language_index("zh-CN"), Some(9));
    assert_eq!(language_index("nl-NL"), None);
}
