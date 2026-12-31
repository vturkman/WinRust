//! topbar: the litterbox.catbox.moe upload (host-tested): expiry choices, curl.exe arguments, the answer's link.

/// How long the host keeps the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Expiry {
    H1,
    H12,
    H24,
    H72,
}

impl Expiry {
    pub(crate) const ALL: [Expiry; 4] = [Expiry::H1, Expiry::H12, Expiry::H24, Expiry::H72];

    pub(crate) fn param(self) -> &'static str {
        match self {
            Expiry::H1 => "1h",
            Expiry::H12 => "12h",
            Expiry::H24 => "24h",
            Expiry::H72 => "72h",
        }
    }
}

/// A file name made of plain characters only.
pub(crate) fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "._- ".contains(c) { c } else { '_' }).take(80).collect();
    if s.trim().is_empty() { "screenshot.png".to_string() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiries() {
        let params: Vec<&str> = Expiry::ALL.iter().map(|e| e.param()).collect();
        assert_eq!(params, ["1h", "12h", "24h", "72h"]);
    }


}
