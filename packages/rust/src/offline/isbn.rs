use crate::IsbnCheck;

const BASE: u64 = 978_000_000_000;

/// The number the database has for a valid ISBN with ten or thirteen digits.
pub fn isbn_key(text: &str) -> Option<u32> {
    let digits = text
        .chars()
        .filter(|character| !matches!(character, '-' | ' '));
    let digits = digits.map(|character| match character {
        'X' | 'x' => Some(10),
        _ => character.to_digit(10),
    });
    let digits: Vec<u32> = digits.collect::<Option<_>>()?;
    let (&check, body) = digits.split_last()?;
    if body.contains(&10) {
        return None;
    }
    let number = body.iter().try_fold(0_u64, |number, &digit| {
        number.checked_mul(10)?.checked_add(u64::from(digit))
    })?;
    let (is_valid, key) = match digits.len() {
        10 => {
            let sum: u32 = digits.iter().zip((1..=10).rev()).map(|(a, b)| a * b).sum();
            (sum % 11 == 0, number)
        }
        13 => {
            let sum: u32 = body
                .iter()
                .zip([1, 3].into_iter().cycle())
                .map(|(a, b)| a * b)
                .sum();
            (
                check < 10 && (sum + check) % 10 == 0,
                number.checked_sub(BASE)?,
            )
        }
        _ => return None,
    };
    u32::try_from(key).ok().filter(|_| is_valid)
}

pub fn isbn13(key: u32) -> String {
    let body = (BASE + u64::from(key)).to_string();
    let digits = body.bytes().map(|byte| u32::from(byte - b'0'));
    let sum: u32 = digits
        .zip([1, 3].into_iter().cycle())
        .map(|(a, b)| a * b)
        .sum();
    format!("{body}{}", (10 - sum % 10) % 10)
}

/// Books with a key of more than nine digits have no ISBN-10.
pub fn isbn10(key: u32) -> Option<String> {
    let body = format!("{key:09}");
    if body.len() != 9 {
        return None;
    }
    let digits = body.bytes().map(|byte| u32::from(byte - b'0'));
    let sum: u32 = digits.zip((2..=10).rev()).map(|(a, b)| a * b).sum();
    let check = match (11 - sum % 11) % 11 {
        10 => "X".to_string(),
        digit => digit.to_string(),
    };
    Some(body + &check)
}

/// Validates any ISBN and converts between ISBN-10 and ISBN-13.
pub fn check_isbn(isbn: &str) -> IsbnCheck {
    let key = isbn_key(isbn);
    IsbnCheck {
        valid: key.is_some(),
        isbn13: key.map(isbn13),
        isbn10: key.and_then(isbn10),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isbns_are_checked_and_converted() {
        let key = isbn_key("978-0-7475-3269-9").unwrap();
        assert_eq!(isbn_key("0747532699"), Some(key));
        assert_eq!(isbn13(key), "9780747532699");
        assert_eq!(isbn10(key).as_deref(), Some("0747532699"));
        let checked_by_x = isbn_key("080442957X").unwrap();
        assert_eq!(isbn10(checked_by_x).as_deref(), Some("080442957X"));
        assert_eq!(isbn10(u32::MAX), None);
        for invalid in [
            "",
            "X",
            "9780747532698",
            "0747532698",
            "abc",
            "97807475326X9",
            "99999999999999999999999999999999",
        ] {
            assert_eq!(isbn_key(invalid), None, "{invalid}");
        }
    }
}
