//! The WinRust page: this fork does not update itself, so it only shows the installed version.

use super::*;

pub(crate) fn winrust_update_rows() -> Vec<Row> {
    vec![Row::Header("WinRust".into()), Row::Info(tr!("rust_settings.installed_version").into(), winrust_version())]
}

pub(crate) fn winrust_version() -> String {
    winrust_common::install::installed_version().unwrap_or_else(|| "-".into())
}
