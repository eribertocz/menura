//! The forms of the values of business metadata, checked by form only (BIZ-3.1, BIZ-3.2,
//! BIZ-3.4, BIZ-3.5).

use menura_model::calendar::parse_date;

/// Whether `text` is a currency code by form: three upper-case ASCII letters (BIZ-3.1).
pub(super) fn is_currency(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_uppercase())
}

/// Whether `text` is a UCUM code by form (BIZ-3.2): one or more printable ASCII characters
/// other than space, every `{` closed by a `}` before the next `{`, and no `}` outside a pair.
pub(super) fn is_ucum(text: &str) -> bool {
    let mut open = false;
    for character in text.chars() {
        match character {
            '{' if open => return false,
            '{' => open = true,
            '}' if !open => return false,
            '}' => open = false,
            '!'..='~' => {}
            _ => return false,
        }
    }
    !text.is_empty() && !open
}

/// Whether `text` is a date `YYYY-MM-DD` of the proleptic Gregorian calendar from
/// `0001-01-01` to `9999-12-31` (BIZ-3.5, CON-4).
pub(super) fn is_date(text: &str) -> bool {
    parse_date(text).is_some()
}

/// Whether `text` is a language tag of BIZ-3.4 in its canonical case:
/// `^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$`.
pub(super) fn is_language_tag(text: &str) -> bool {
    let mut parts = text.split('-');
    let language = parts.next().unwrap_or_default();
    if !((2..=3).contains(&language.len())
        && language.bytes().all(|byte| byte.is_ascii_lowercase()))
    {
        return false;
    }
    let mut next = parts.next();
    if next.is_some_and(is_script) {
        next = parts.next();
    }
    if next.is_some_and(is_region) {
        next = parts.next();
    }
    next.is_none()
}

/// Whether `part` is a script subtag: four ASCII letters, only the first upper-case.
fn is_script(part: &str) -> bool {
    let bytes = part.as_bytes();
    bytes.len() == 4
        && bytes.split_first().is_some_and(|(first, rest)| {
            first.is_ascii_uppercase() && rest.iter().all(u8::is_ascii_lowercase)
        })
}

/// Whether `part` is a region subtag: two upper-case ASCII letters or three digits.
fn is_region(part: &str) -> bool {
    let bytes = part.as_bytes();
    (bytes.len() == 2 && bytes.iter().all(u8::is_ascii_uppercase))
        || (bytes.len() == 3 && bytes.iter().all(u8::is_ascii_digit))
}

#[cfg(test)]
mod tests {
    use super::{is_currency, is_date, is_language_tag, is_ucum};

    #[test]
    fn biz_3_1_currency_codes_by_form() {
        assert!(is_currency("EUR"));
        assert!(is_currency("XYZ"));
        for code in ["eur", "EURO", "EU", "", "E1R", "\u{c9}UR"] {
            assert!(!is_currency(code), "{code}");
        }
    }

    #[test]
    fn biz_3_2_ucum_codes_by_form() {
        for code in [
            "kg",
            "h",
            "%",
            "kW.h",
            "{orders}",
            "1",
            "m/s2",
            "{a}{b}",
            "10*3{cells}",
        ] {
            assert!(is_ucum(code), "{code}");
        }
        for code in [
            "", "k g", "{orders", "orders}", "{a{b}}", "}{", "\u{b0}C", "a\tb",
        ] {
            assert!(!is_ucum(code), "{code}");
        }
    }

    #[test]
    fn biz_3_5_dates_of_the_proleptic_gregorian_calendar() {
        for date in [
            "0001-01-01",
            "9999-12-31",
            "2024-02-29",
            "2000-02-29",
            "2026-11-02",
        ] {
            assert!(is_date(date), "{date}");
        }
        for date in [
            "0000-01-01",
            "2026-02-30",
            "1900-02-29",
            "2026-2-3",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "2026-04-31",
            "20260101",
            "2026-01-01T00:00:00",
            "２０２６-01-01",
        ] {
            assert!(!is_date(date), "{date}");
        }
    }

    #[test]
    fn biz_3_4_language_tags_in_canonical_case() {
        for tag in [
            "de",
            "deu",
            "de-CH",
            "zh-Hant-TW",
            "es-419",
            "zh-Hant",
            "sr-Latn-RS",
        ] {
            assert!(is_language_tag(tag), "{tag}");
        }
        for tag in [
            "",
            "de-de",
            "EN",
            "de_DE",
            "d",
            "deut",
            "zh-hant",
            "zh-HANT-TW",
            "es-41",
            "de-CH-x",
            "de-",
            "-de",
            "en-US-POSIX",
        ] {
            assert!(!is_language_tag(tag), "{tag}");
        }
    }
}
