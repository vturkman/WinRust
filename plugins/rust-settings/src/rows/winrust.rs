//! The WinRust page: this fork does not update itself, so it shows the installed version and the extra apps.

use super::*;

pub(crate) fn winrust_update_rows() -> Vec<Row> {
    let mut rows = vec![Row::Header("WinRust".into()), Row::Info(tr!("rust_settings.installed_version").into(), winrust_version())];
    rows.extend(extras::rows());
    rows
}

pub(crate) fn winrust_version() -> String {
    winrust_common::install::installed_version().unwrap_or_else(|| "-".into())
}
