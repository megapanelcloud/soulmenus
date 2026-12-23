//! Numbers and ids as placeholders write them.

/// A number as placeholders write it, also with commas between the thousands.
pub fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    text.parse()
        .ok()
        .or_else(|| {
            let (whole, _) = text.split_once('.').unwrap_or((text, ""));
            let mut groups = whole.trim_start_matches(['-', '+']).split(',');
            let first = groups.next()?;
            let grouped = (1..=3).contains(&first.len())
                && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
            grouped.then(|| text.replace(',', "").parse().ok())?
        })
        .filter(|n: &f64| n.is_finite())
}

pub(crate) fn is_uuid(text: &str) -> bool {
    let lengths: Vec<usize> = text.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_placeholders_write_them() {
        for (text, number) in [
            ("5", Some(5.0)),
            (" 1,234,567.5 ", Some(1_234_567.5)),
            ("-1,000", Some(-1000.0)),
            ("1,5", None),
            ("1,2345", None),
            ("", None),
            ("nan", None),
            ("%x_y%", None),
        ] {
            assert_eq!(parse_number(text), number, "{text}");
        }
    }

    #[test]
    fn uuids() {
        assert!(is_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        assert!(!is_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf"));
        assert!(!is_uuid("zzzzzzzz-44e9-4726-a5be-fca90e38aaf5"));
    }
}
