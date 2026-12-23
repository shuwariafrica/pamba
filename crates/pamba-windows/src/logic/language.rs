//! What is reckoned of a language by its tag, with no platform in it: the side it is read
//! from, a tag as an environment names one, and two words in an order a person expects.

use std::cmp::Ordering;

/// The scripts written from the right, by their four letters in a tag.
const FROM_RIGHT_SCRIPTS: [&str; 8] = [
    "arab", "hebr", "thaa", "syrc", "nkoo", "adlm", "rohg", "mand",
];

/// The languages most often written from the right where their tag names no script.
const FROM_RIGHT_LANGUAGES: [&str; 12] = [
    "ar", "he", "iw", "fa", "ur", "ps", "sd", "ug", "yi", "dv", "ckb", "syr",
];

/// Whether the language `tag` names, as `ar-EG`, `sw` or `ks-Deva`, is read from the right. A
/// script named in the tag decides it; where none is named, the language does.
#[must_use]
pub fn reads_from_right(tag: &str) -> bool {
    let mut parts = tag.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let script = parts
        .find(|part| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase);
    match script {
        Some(script) => FROM_RIGHT_SCRIPTS.contains(&script.as_str()),
        None => FROM_RIGHT_LANGUAGES.contains(&language.as_str()),
    }
}

/// The tag a locale named as an environment names one is, such as `sw_TZ.UTF-8@euro`: `sw-TZ`.
/// None for `C`, `POSIX` and what names no language.
#[must_use]
pub fn of_environment(named: &str) -> Option<String> {
    let named = named.split(['.', '@']).next().unwrap_or_default();
    if named.is_empty() || named.eq_ignore_ascii_case("C") || named.eq_ignore_ascii_case("POSIX") {
        return None;
    }
    let letters =
        |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric());
    named
        .split('_')
        .all(letters)
        .then(|| named.replace('_', "-"))
}

/// `one` against `other` with no language to order them by: letters without their case, and a
/// run of digits as the number it writes, so that "Room 2" stands before "Room 10". What a
/// system that has no ordering of its own falls back to.
#[must_use]
pub fn plainly(one: &str, other: &str) -> Ordering {
    let (mut left, mut right) = (one.chars().peekable(), other.chars().peekable());
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let number = |letters: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut digits = String::new();
                    while let Some(digit) = letters.next_if(char::is_ascii_digit) {
                        digits.push(digit);
                    }
                    let digits = digits.trim_start_matches('0').to_owned();
                    (digits.len(), digits)
                };
                let ordered = number(&mut left).cmp(&number(&mut right));
                if ordered != Ordering::Equal {
                    return ordered;
                }
            }
            (Some(a), Some(b)) => {
                let ordered = a.to_lowercase().cmp(b.to_lowercase());
                if ordered != Ordering::Equal {
                    return ordered;
                }
                left.next();
                right.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{of_environment, plainly, reads_from_right};

    #[test]
    fn a_script_in_a_tag_decides_its_side_and_else_its_language_does() {
        for tag in [
            "ar",
            "ar-EG",
            "he-IL",
            "fa",
            "ur-PK",
            "ks-Arab",
            "uz-Arab-AF",
            "sw-Arab",
        ] {
            assert!(reads_from_right(tag), "{tag}");
        }
        for tag in [
            "sw",
            "sw-TZ",
            "en-GB",
            "ks-Deva",
            "uz-Latn",
            "ar-Latn",
            "zh-Hant-TW",
            "",
        ] {
            assert!(!reads_from_right(tag), "{tag}");
        }
    }

    #[test]
    fn an_environments_locale_is_a_tag_and_c_is_none() {
        assert_eq!(of_environment("sw_TZ.UTF-8").as_deref(), Some("sw-TZ"));
        assert_eq!(of_environment("en_GB").as_deref(), Some("en-GB"));
        assert_eq!(
            of_environment("ca_ES.UTF-8@valencia").as_deref(),
            Some("ca-ES")
        );
        assert_eq!(of_environment("sw").as_deref(), Some("sw"));
        for none in ["C", "POSIX", "C.UTF-8", "", "../etc"] {
            assert_eq!(of_environment(none), None, "{none}");
        }
    }

    #[test]
    fn words_are_ordered_without_their_case_and_digits_as_numbers() {
        assert_eq!(plainly("Room 2", "Room 10"), Ordering::Less);
        assert_eq!(plainly("room 010", "Room 10"), Ordering::Equal);
        assert_eq!(plainly("cash", "Cash"), Ordering::Equal);
        assert_eq!(plainly("Asha", "Baraka"), Ordering::Less);
        assert_eq!(plainly("Asha", "Ash"), Ordering::Greater);
    }
}
