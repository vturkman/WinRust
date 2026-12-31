//! topbar: screenshot expiry choices and safe file names. This fork uploads nothing.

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

}

/// A file name made of plain characters only.
pub(crate) fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "._- ".contains(c) { c } else { '_' }).take(80).collect();
    if s.trim().is_empty() { "screenshot.png".to_string() } else { s }
}
