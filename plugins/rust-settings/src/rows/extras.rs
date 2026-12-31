//! Extra apps written in Rust, on the WinRust page. Nothing is bundled: each one comes from its own publisher (winget, or
//! its release page), so its updates arrive without a new WinRust build.

use super::*;
use std::{path::Path, time::Duration};
use winrust_common::launch::{executable_args, session_user_args_wait, system_program};

/// (name, winget id). WinRust never downloads these itself.
const WINGET_APPS: [(&str, &str); 2] = [("Zed", "ZedIndustries.Zed"), ("Alacritty", "Alacritty.Alacritty")];
/// Not in winget; it has its own updater.
const RUSTYRAR_PAGE: &str = "https://github.com/Sujalx77/Rustyrar/releases/latest";
const TASK: &str = "WinRust Extra Apps";

#[derive(Clone, Copy)]
pub(crate) enum Extra {
    /// Installs the winget app at this index, or upgrades it when it is already there.
    Install(usize),
    RustyRar,
    WeeklyOn,
    WeeklyOff,
}

pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![Row::Header(tr!("rust_settings.extra_apps").into())];
    for (i, (name, _)) in WINGET_APPS.iter().enumerate() {
        rows.push(Row::Item((*name).into(), tr!("rust_settings.install_or_update").into(), Cmd::Extra(Extra::Install(i))));
    }
    rows.extend([
        Row::Item("RustyRAR".into(), tr!("rust_settings.open_download_page").into(), Cmd::Extra(Extra::RustyRar)),
        Row::Item(tr!("rust_settings.update_every_week").into(), "Zed, Alacritty".into(), Cmd::Extra(Extra::WeeklyOn)),
        Row::Item(tr!("rust_settings.stop_weekly_update").into(), String::new(), Cmd::Extra(Extra::WeeklyOff)),
    ]);
    rows
}

fn upgrade_line() -> String {
    let each: Vec<String> = WINGET_APPS.iter()
        .map(|(_, id)| format!("winget upgrade -e --id {id} -h"))
        .collect();
    each.join(" & ")
}

/// `false`: it could not be started.
pub(crate) fn run(extra: Extra) -> bool {
    let conhost = system_program("conhost.exe");
    match extra {
        // a console of its own, left open: winget shows the license terms and the result there
        Extra::Install(i) => executable_args(Path::new(&conhost), &["cmd.exe", "/k", "winget", "install", "-e", "--id", WINGET_APPS[i].1]),
        Extra::RustyRar => executable_args(Path::new(&system_program("explorer.exe")), &[RUSTYRAR_PAGE]),
        // the signed-in user's own task, not elevated
        Extra::WeeklyOn => {
            let action = format!("\"{conhost}\" --headless cmd.exe /c \"{}\"", upgrade_line());
            session_user_args_wait(Path::new(&system_program("schtasks.exe")), &["/Create", "/F", "/SC", "WEEKLY", "/D", "SUN", "/ST", "12:00", "/TN", TASK, "/TR", &action], Duration::from_secs(20))
        }
        Extra::WeeklyOff => session_user_args_wait(Path::new(&system_program("schtasks.exe")), &["/Delete", "/F", "/TN", TASK], Duration::from_secs(20)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weekly_line_upgrades_every_winget_app() {
        let line = upgrade_line();
        assert!(WINGET_APPS.iter().all(|(_, id)| line.contains(id)), "{line}");
        // schtasks refuses a longer /TR
        assert!(line.len() + 60 < 261, "{}", line.len());
    }
}
