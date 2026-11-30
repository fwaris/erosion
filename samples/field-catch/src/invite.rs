use bip39::Language;

// Each broker ID has eight base-32 digits (40 bits). Three indices into the
// fixed English word list use 33 bits, leaving seven for a spoken number.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

fn short_words() -> &'static [&'static str] {
    static WORDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        serde_json::from_str(include_str!("../service/functions/short-words.json"))
            .expect("valid bundled invite word list")
    })
}

pub(super) fn compact_code(value: u64) -> String {
    let combinations = (short_words().len().pow(2) * 10) as u64;
    format!("FC{}", encode(value % combinations, 6))
}

/// Encode broker entropy in the invite format requested by the client.
pub fn invite_code(value: u64, short: bool) -> String {
    if short {
        compact_code(value)
    } else {
        encode(value, 8)
    }
}

fn encode(value: u64, digits: usize) -> String {
    (0..digits)
        .rev()
        .map(|i| ALPHABET[((value >> (5 * i)) & 31) as usize] as char)
        .collect()
}

fn raw_value(raw: &str) -> Option<u64> {
    if raw.len() != 8 {
        return None;
    }
    raw.bytes().try_fold(0, |value, ch| {
        let digit = ALPHABET
            .iter()
            .position(|&c| c == ch.to_ascii_uppercase())?;
        Some((value << 5) | digit as u64)
    })
}

pub fn phrase(raw: &str) -> Option<String> {
    let value = raw_value(raw)?;
    if raw[..2].eq_ignore_ascii_case("FC") {
        let short = short_words();
        let index = (value & ((1 << 30) - 1)) as usize;
        if index < short.len() * short.len() * 10 {
            return Some(format!(
                "{} {} {}",
                short[index / 10 / short.len()],
                short[index / 10 % short.len()],
                index % 10
            ));
        }
    }
    let words = Language::English.word_list();
    let word = |shift: u32| words[((value >> shift) & 2047) as usize];
    Some(format!(
        "{} {} {} {}",
        word(29),
        word(18),
        word(7),
        value & 127
    ))
}

pub fn broker_code(input: &str) -> Option<String> {
    let input = input.trim();
    if raw_value(input).is_some() {
        return Some(input.to_ascii_uppercase());
    }
    let lower = input.to_ascii_lowercase();
    let mut parts = lower
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|p| !p.is_empty());
    let mut candidate = parts.clone();
    if let (Some(a), Some(b), Some(d), None) = (
        candidate.next(),
        candidate.next(),
        candidate.next(),
        candidate.next(),
    ) {
        if d.len() != 1 || !d.as_bytes()[0].is_ascii_digit() {
            return None;
        }
        let words = short_words();
        let ordinal =
            (words.binary_search(&a).ok()? * words.len() + words.binary_search(&b).ok()?) * 10
                + usize::from(d.as_bytes()[0] - b'0');
        return Some(compact_code(ordinal as u64));
    }
    let mut value = 0u64;
    for _ in 0..3 {
        value = (value << 11) | u64::from(Language::English.find_word(parts.next()?)?);
    }
    let suffix = parts.next()?;
    if suffix.len() > 3 || !suffix.bytes().all(|b| b.is_ascii_digit()) || parts.next().is_some() {
        return None;
    }
    let number: u8 = suffix.parse().ok()?;
    if number > 127 {
        return None;
    }
    value = (value << 7) | u64::from(number);
    Some(
        (0..8)
            .rev()
            .map(|i| ALPHABET[((value >> (5 * i)) & 31) as usize] as char)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_invites_round_trip_at_word_and_digit_boundaries() {
        let words = short_words();
        assert!(words.windows(2).all(|p| p[0] < p[1]));
        for first in words {
            for last in [words[0], words[words.len() - 1]] {
                for digit in [0, 9] {
                    let text = format!("{first} {last} {digit}");
                    let id = broker_code(&text).unwrap();
                    assert_eq!(phrase(&id), Some(text.clone()));
                    assert_eq!(
                        broker_code(&text.to_uppercase().replace(' ', "-")),
                        Some(id)
                    );
                }
            }
        }
        assert!(broker_code("able able 10").is_none());
    }

    #[test]
    fn phrases_preserve_the_existing_broker_ids() {
        assert_eq!(
            phrase("AAAAAAAA").as_deref(),
            Some("abandon abandon abandon 0")
        );
        assert_eq!(phrase("99999999").as_deref(), Some("zoo zoo zoo 127"));
        for code in ["AAAAAAAA", "99999999", "ABC23456", "MZY7A2W3"] {
            let display = phrase(code).unwrap();
            assert_eq!(broker_code(&display).as_deref(), Some(code));
            assert_eq!(
                broker_code(&display.to_uppercase().replace(' ', "-")).as_deref(),
                Some(code)
            );
            assert_eq!(broker_code(&code.to_lowercase()).as_deref(), Some(code));
        }
        for bad in [
            "hello",
            "zoo zoo zoo 128",
            "zoo zoo zoo",
            "zoo zoo zoo 2 extra",
            "O0000000",
        ] {
            assert!(broker_code(bad).is_none());
        }
    }
}
