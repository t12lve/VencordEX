//! Versions logicielles : versions Discord (`app-1.0.9275`) et tags de release GitHub.

use std::fmt;

/// Version à quatre composantes, comparaison lexicographique.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub [u32; 4]);

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self([major, minor, patch, 0])
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        if d != 0 {
            write!(f, "{a}.{b}.{c}.{d}")
        } else {
            write!(f, "{a}.{b}.{c}")
        }
    }
}

/// Analyse stricte d'une version à 2 à 4 composantes numériques (comme `System.Version.TryParse`).
pub fn parse_version(text: &str) -> Option<Version> {
    if text.is_empty() {
        return None;
    }
    let parts: Vec<&str> = text.split('.').collect();
    if !(2..=4).contains(&parts.len()) {
        return None;
    }
    let mut out = [0u32; 4];
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // Les composantes `System.Version` tiennent sur 31 bits.
        let value: u32 = part.parse().ok()?;
        if value > i32::MAX as u32 {
            return None;
        }
        out[i] = value;
    }
    Some(Version(out))
}

/// Analyse d'un tag GitHub : `v1.1.2`, `1.2`, `1.2.0-beta`, `v1.2.3.4`.
pub fn parse_remote_tag(tag: &str) -> Option<Version> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    if let Some(v) = parse_version(clean) {
        return Some(v);
    }
    // Repli : préfixe numérique `^\d+\.\d+(\.\d+)?`, complété en `.0` s'il n'a qu'un point.
    let bytes = clean.as_bytes();
    let mut i = 0;
    let mut parts: Vec<&str> = Vec::new();
    loop {
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            break;
        }
        parts.push(&clean[start..i]);
        if parts.len() == 3 {
            break;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            // Ne consomme le point que s'il est suivi d'un chiffre.
            if i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                i += 1;
                continue;
            }
        }
        break;
    }
    if parts.len() == 2 || parts.len() == 3 {
        let mut norm = parts.join(".");
        if parts.len() == 2 {
            norm.push_str(".0");
        }
        return parse_version(&norm);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_strict_versions() {
        assert_eq!(parse_version("1.0.9275"), Some(Version([1, 0, 9275, 0])));
        assert_eq!(parse_version("1.1.2.0"), Some(Version([1, 1, 2, 0])));
        assert_eq!(parse_version("1"), None);
        assert_eq!(parse_version("1.2.x"), None);
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("1.2.3.4.5"), None);
        assert_eq!(parse_version("1..2"), None);
    }

    #[test]
    fn parses_remote_tags() {
        assert_eq!(parse_remote_tag("v1.1.2"), Some(Version([1, 1, 2, 0])));
        assert_eq!(parse_remote_tag("V1.2.0"), Some(Version([1, 2, 0, 0])));
        assert_eq!(parse_remote_tag("1.3"), Some(Version([1, 3, 0, 0])));
        assert_eq!(parse_remote_tag("1.3.1"), Some(Version([1, 3, 1, 0])));
        assert_eq!(
            parse_remote_tag("v1.3.1-beta.2"),
            Some(Version([1, 3, 1, 0]))
        );
        assert_eq!(parse_remote_tag("1.3.0-rc1"), Some(Version([1, 3, 0, 0])));
        assert_eq!(parse_remote_tag("1.2.3.4"), Some(Version([1, 2, 3, 4])));
        assert_eq!(parse_remote_tag("release"), None);
        assert_eq!(parse_remote_tag(""), None);
    }

    #[test]
    fn compares_versions() {
        let current = Version::new(1, 1, 2);
        assert!(parse_remote_tag("v1.1.3").unwrap() > current);
        assert!(parse_remote_tag("v1.2").unwrap() > current);
        assert!(parse_remote_tag("v1.1.2").unwrap() <= current);
        assert!(parse_remote_tag("v1.1.2.0").unwrap() <= current);
        assert_eq!(current.to_string(), "1.1.2");
    }
}
