//! 固定したProject X0213表の標準Unicode列だけを使用する。
include!("jisx0213_table.rs");

pub(crate) fn resolve(code: &str) -> Option<&'static str> {
    let (code, expected_plane) = if let Some(code) = code.strip_prefix("第3水準") {
        (code, Some(1))
    } else if let Some(code) = code.strip_prefix("第4水準") {
        (code, Some(2))
    } else {
        (code, None)
    };
    let parts: Vec<_> = code.split('-').collect();
    if parts.len() != 3
        || !matches!(parts[0], "1" | "2")
        || parts[1..]
            .iter()
            .any(|s| s.is_empty() || s.len() > 2 || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let plane: u16 = parts[0].parse().ok()?;
    if expected_plane.is_some_and(|p| p != plane) {
        return None;
    }
    let ku: u16 = parts[1].parse().ok()?;
    let ten: u16 = parts[2].parse().ok()?;
    if !(1..=94).contains(&ku) || !(1..=94).contains(&ten) {
        return None;
    }
    let base = if plane == 1 { 0x20 } else { 0xa0 };
    let key = ((ku + base) << 8) | (ten + base);
    let index = MAPPING.binary_search_by_key(&key, |&(key, _)| key).ok()?;
    Some(MAPPING[index].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plane_coordinate_matches_the_vendored_standard_column() {
        let source = include_str!("../../../data/jisx0213/jisx0213-2004-8bit-std.txt");
        let expected: std::collections::BTreeMap<u16, String> = source
            .lines()
            .filter(|line| line.starts_with("0x"))
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let key = u16::from_str_radix(&fields.next().unwrap()[2..], 16).unwrap();
                let value = fields.next().unwrap().strip_prefix("U+")?;
                let value: String = value
                    .split('+')
                    .map(|v| char::from_u32(u32::from_str_radix(v, 16).unwrap()).unwrap())
                    .collect();
                Some((key, value))
            })
            .collect();
        assert_eq!(expected.len(), 11233);
        assert_eq!(MAPPING.len(), expected.len());
        assert!(MAPPING.windows(2).all(|w| w[0].0 < w[1].0));
        for plane in 1..=2 {
            for ku in 1..=94 {
                for ten in 1..=94 {
                    let base = if plane == 1 { 0x20 } else { 0xa0 };
                    let key = ((ku + base) << 8) | (ten + base);
                    assert_eq!(
                        resolve(&format!("{plane}-{ku}-{ten}")),
                        expected.get(&key).map(String::as_str)
                    );
                }
            }
        }
    }

    #[test]
    fn boundaries_reserved_and_missing_rows() {
        for (code, expected) in [
            ("1-1-1", Some("\u{3000}")),
            ("1-94-94", Some("繫")),
            ("2-1-1", Some("𠂉")),
            ("2-94-86", Some("𪚲")),
            ("2-94-94", None),
            ("2-2-1", None),
            ("1-4-92", None),
            ("1-13-80", None), // Windows代替値のある予約位置も解決しない。
            ("1-0-1", None),
            ("1-1-0", None),
            ("1-95-1", None),
            ("2-1-95", None),
        ] {
            assert_eq!(resolve(code), expected, "{code}");
        }
    }
}
