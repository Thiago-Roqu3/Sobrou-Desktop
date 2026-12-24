use chrono::{Datelike, Days, Months, NaiveDate as Date};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const CATEGORIES: [&str; 8] = [
    "cat_food",
    "cat_grocery",
    "cat_transport",
    "cat_fun",
    "cat_health",
    "cat_bills",
    "cat_shopping",
    "cat_other",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Expense {
    pub id: i64,
    pub cents: i64,
    pub category: usize,
    pub date: Date,
    pub note: String,
}

#[derive(Debug, PartialEq)]
pub struct Budget {
    pub remaining: i64,
    pub daily: i64,
    pub days: u32,
    pub hundredths: i128,
    pub status: &'static str,
}

pub fn month(date: Date) -> Date {
    date.with_day(1).unwrap()
}

pub fn last(date: Date) -> Date {
    month(date) + Months::new(1) - Days::new(1)
}

// The daily allowance only applies to the current month.
pub fn budget(limit: i64, spent: i64, today: Date) -> Budget {
    assert!(limit > 0 && spent >= 0);
    let days = last(today).day() - today.day() + 1;
    let remaining = limit - spent;
    let scaled = i128::from(spent) * 100;
    Budget {
        remaining,
        days,
        daily: remaining.max(0) / i64::from(days),
        hundredths: scaled * 100 / i128::from(limit),
        status: if remaining < 0 {
            "over_limit"
        } else if scaled > i128::from(limit) * 70 {
            "near_limit"
        } else {
            "within_budget"
        },
    }
}

pub fn search_key(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

// Accept whole monetary units or one/two decimal digits. Reject ambiguous grouping.
pub fn amount(input: &str) -> Option<i64> {
    let input = input.trim();
    let (whole, fraction) = input.rsplit_once([',', '.']).unwrap_or((input, "00"));
    let normalized;
    let whole = if whole.contains([',', '.']) {
        let sep = if input.as_bytes().get(whole.len()) == Some(&b',') {
            '.'
        } else {
            ','
        };
        let mut groups = whole.split(sep);
        if !(1..=3).contains(&groups.next()?.len()) || groups.any(|g| g.len() != 3) {
            return None;
        }
        normalized = whole.replace(sep, "");
        &normalized
    } else {
        whole
    };
    if fraction.is_empty()
        || fraction.len() > 2
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let cents = fraction.parse::<i64>().ok()? * if fraction.len() == 1 { 10 } else { 1 };
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents)
        .filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_examples() {
        let date = Date::from_ymd_opt(2027, 3, 12).unwrap();
        let b = budget(200000, 75000, date);
        assert_eq!(
            (b.remaining, b.days, b.daily, b.hundredths),
            (125000, 20, 6250, 3750)
        );
        for (spent, key) in [
            (7000, "within_budget"),
            (7001, "near_limit"),
            (10000, "near_limit"),
            (10001, "over_limit"),
        ] {
            assert_eq!(budget(10000, spent, date).status, key);
        }
        assert_eq!(budget(1, i64::MAX, date).daily, 0);
        assert_eq!(budget(i64::MAX, i64::MAX, date).hundredths, 10000);
        assert_eq!(
            budget(101, 0, Date::from_ymd_opt(2028, 2, 27).unwrap()).daily,
            33
        );
        assert_eq!(
            budget(123, 0, Date::from_ymd_opt(2028, 12, 31).unwrap()).daily,
            123
        );
    }
    #[test]
    fn inputs() {
        assert_eq!(amount("0,01"), Some(1));
        assert_eq!(amount("3.000,00"), Some(300000));
        assert_eq!(amount("1,230.99"), Some(123099));
        assert_eq!(amount("3,00.55"), None);
        assert_eq!(amount("10.5"), Some(1050));
        assert_eq!(amount("92233720368547758,07"), Some(i64::MAX));
        for input in ["", "0", "-3", "2.500", "1,2.0", "92233720368547758,08"] {
            assert_eq!(amount(input), None);
        }
        assert_eq!(search_key(" CAFÉ São "), "cafe sao");
    }
}
