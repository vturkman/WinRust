//! Replaces installed exes with a downloaded one, all targets or none. A running exe cannot be overwritten but can be
//! renamed: the old one becomes `<name>.old` (deleted by the next run). The new file is staged as `<name>.new` first and
//! moved in with one rename, so a power cut never leaves a half-written exe. Also a test target (std only).
use std::{fs, path::{Path, PathBuf}};

use crate::staging;

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}.{ext}", p.display()))
}

/// A free name for the old file: a previous `.old` may still belong to a running program.
fn aside(dst: &Path) -> PathBuf {
    olds(dst).iter().for_each(|(_, p)| drop(fs::remove_file(p)));
    let Some((last, _)) = olds(dst).pop() else { return with_ext(dst, "old") };
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    with_ext(dst, &format!("old{}", t.max(last.saturating_add(1)))) // the newest also when the clock was set back
}

// Integer parsing alone also accepts a leading plus and padding, which the updater never writes.
fn positive_decimal(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn is_staging_dir(name: &str) -> bool {
    name.strip_prefix("update-").is_some_and(|pid| positive_decimal(pid) && pid.parse::<u32>().is_ok())
}

/// The files `aside` has made for `dst`, the newest last.
fn olds(dst: &Path) -> Vec<(u64, PathBuf)> {
    let (Some(dir), Some(name)) = (dst.parent(), dst.file_name()) else { return vec![] };
    let prefix = format!("{}.old", name.to_string_lossy()).to_lowercase();
    let mut v: Vec<(u64, PathBuf)> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        let t = n.strip_prefix(&prefix)?;
        // aside writes only a bare .old or a positive decimal number without padding.
        if (!t.is_empty() && !positive_decimal(t)) || !e.file_type().ok()?.is_file() { return None; }
        Some((if t.is_empty() { 0 } else { t.parse().ok()? }, e.path()))
    }).collect();
    v.sort();
    v
}

/// Uninstall must remove backups before the live exe, or the next sweep could bring it back.
pub(crate) fn target_files(t: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = olds(t).into_iter().map(|(_, p)| p).collect();
    files.extend(staging::leftovers(t));
    files.extend([with_ext(t, "new"), t.to_owned()].into_iter().filter(|p| p.is_file()));
    files
}

/// A swap cut between its two renames leaves no exe, only `.old*` and `.new`: puts the version it had just moved aside back.
pub(crate) fn recover(t: &Path) -> std::io::Result<()> {
    if !t.try_exists()? && let Some((_, old)) = olds(t).pop() {
        fs::rename(old, t)?;
    }
    Ok(())
}

/// Only remove leftovers belonging to this target. Keep the backups if recovery failed.
pub(crate) fn sweep_target(t: &Path, restore: bool) {
    if restore && recover(t).is_err() { return; }
    let backups = olds(t);
    if restore && !backups.is_empty() && !t.is_file() { return; }
    for (_, old) in backups {
        let _ = fs::remove_file(old);
    }
    let _ = fs::remove_file(with_ext(t, "new"));
    for tmp in staging::leftovers(t) {
        let _ = fs::remove_file(tmp);
    }
}

pub(crate) fn swap_all(new: &Path, targets: &[PathBuf]) -> Result<(), String> {
    swap_with_backups(new, targets).map(drop)
}

/// Keep the path chosen by this swap. An older, still running launcher may also have a backup.
pub(crate) fn swap_launcher(new: &Path, target: &Path) -> Result<PathBuf, String> {
    let target = target.to_owned();
    let mut done = swap_with_backups(new, std::slice::from_ref(&target))?;
    Ok(done.pop().expect("one launcher target").1)
}

/// Replace in one rename. A missing or busy backup must never leave WinRust.exe absent.
pub(crate) fn restore_launcher(target: &Path, backup: PathBuf) -> Result<(), String> {
    fs::rename(&backup, target).map_err(|e| format!("{}: {e}", backup.display()))
}

fn swap_with_backups<'a>(new: &Path, targets: &'a [PathBuf]) -> Result<Vec<(&'a PathBuf, PathBuf)>, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for t in targets {
        let stage = with_ext(t, "new");
        if let Err(e) = fs::copy(new, &stage) {
            targets.iter().for_each(|t| drop(fs::remove_file(with_ext(t, "new"))));
            return Err(err(t, e));
        }
    }
    let mut done: Vec<(&PathBuf, PathBuf)> = vec![];
    for t in targets {
        let old = aside(t);
        let moved = fs::rename(t, &old).map_err(|e| err(t, e)).and_then(|_| {
            fs::rename(with_ext(t, "new"), t).map_err(|e| {
                let _ = fs::rename(&old, t);
                err(t, e)
            })
        });
        match moved {
            Ok(()) => done.push((t, old)),
            Err(e) => {
                for (d, o) in done.iter().rev() {
                    let _ = fs::rename(o, d);
                }
                targets.iter().for_each(|t| drop(fs::remove_file(with_ext(t, "new"))));
                return Err(e);
            }
        }
    }
    Ok(done)
}

/// Removes a folder, trying again for up to `tries` x 100 ms: a program that was just ended holds its exe a little longer.
pub(crate) fn remove_dir(dir: &Path, tries: u32) -> Result<(), String> {
    for left in (0..tries).rev() {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                if left == 0 {
                    return Err(format!("{}: {e}", dir.display()));
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            _ => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_removed_once_its_program_has_ended() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("busy");
        let hold = |p: &Path| fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(p).unwrap();
        let busy = hold(&d.join("a.exe"));
        assert!(remove_dir(&d, 2).is_err() && d.join("a.exe").exists());
        let ends = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(busy);
        });
        remove_dir(&d, 50).unwrap();
        ends.join().unwrap();
        assert!(!d.exists());
        remove_dir(&d, 1).unwrap(); // nothing there: nothing to do
    }

    struct Dir(PathBuf);
    impl std::ops::Deref for Dir {
        type Target = Path;
        fn deref(&self) -> &Path { &self.0 }
    }
    impl Drop for Dir {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }
    fn dir(n: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("winrust-swap-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    #[test]
    fn only_plain_process_ids_name_staging_directories() {
        assert!(is_staging_dir("update-123"));
        for name in ["update-", "update-0", "update-+123", "update-00123", "update-4294967296", "update-self-123"] {
            assert!(!is_staging_dir(name), "{name}");
        }
    }

    #[test]
    fn uninstall_includes_only_our_swap_files_before_the_live_exe() {
        let d = dir("uninstall");
        let t = d.join("app.exe");
        for n in ["app.exe.old01", "app.exe.old.notes", "other.exe.new"] { fs::write(d.join(n), n).unwrap(); }
        assert!(target_files(&t).is_empty());
        let files = ["app.exe.old", "app.exe.old123", "app.exe.new", "app.exe"].map(|n| d.join(n));
        for p in &files[..3] { fs::write(p, b"backup").unwrap(); }
        assert_eq!(target_files(&t), files[..3]);
        fs::write(&t, b"installed").unwrap();
        assert_eq!(target_files(&t), files);
    }

    #[test]
    fn sweep_and_uninstall_only_recognize_abandoned_install_copies() {
        let d = dir("install-stages");
        let t = d.join("app.exe");
        let stale = d.join("APP.EXE.install-4294967295-99");
        let active = with_ext(&t, &format!("install-{}-0", std::process::id()));
        let dir = d.join("app.exe.install-4294967295-1");
        fs::create_dir(&dir).unwrap();
        let keep = ["other.exe.install-4294967295-0", "app.exe.install-0-0", "app.exe.install-4294967296-0",
                    "app.exe.install-01-0", "app.exe.install-4294967295-00", "app.exe.install-4294967295-100",
                    "app.exe.install-4294967295-1.txt", "app.exe.install-+1-0"];
        for name in keep { fs::write(d.join(name), b"unrelated").unwrap(); }
        fs::write(&active, b"busy").unwrap();
        fs::write(&stale, b"partial").unwrap();
        assert_eq!(target_files(&t), std::slice::from_ref(&stale));
        sweep_target(&t, true);
        assert!(!stale.exists() && active.exists() && dir.is_dir());
        for name in keep { assert!(d.join(name).exists(), "{name}"); }
    }

    #[test]
    fn sweep_only_removes_the_targets_own_swap_files() {
        let d = dir("sweep");
        let t = d.join("app.exe");
        let keep = ["app.exe", "app.exe.older", "app.exe.old.notes", "other.exe.old", "other.exe.new",
                    "my.exe.old.zip", "app.exe.old+1", "app.exe.old01"];
        let remove = ["app.exe.old", "APP.EXE.OLD123", "app.exe.new"];
        for name in keep.into_iter().chain(remove) { fs::write(d.join(name), name).unwrap(); }
        sweep_target(&t, true);
        for name in keep { assert_eq!(fs::read_to_string(d.join(name)).unwrap(), name); }
        for name in remove { assert!(!d.join(name).exists(), "{name}"); }
    }

    #[test]
    fn sweep_keeps_backups_until_recovery_succeeds_and_respects_retired_updaters() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("sweep-recover");
        let t = d.join("app.exe");
        let old = with_ext(&t, "old");
        let newest = with_ext(&t, "old42");
        fs::write(&old, "v1").unwrap();
        fs::write(&newest, "v2").unwrap();
        let busy = fs::OpenOptions::new().read(true).share_mode(1).open(&newest).unwrap();
        sweep_target(&t, true);
        assert!(!t.exists() && old.exists() && newest.exists());
        drop(busy);
        sweep_target(&t, true);
        assert_eq!(fs::read_to_string(&t).unwrap(), "v2");
        assert!(!old.exists() && !newest.exists());
        fs::rename(&t, &old).unwrap();
        sweep_target(&t, false);
        assert!(!t.exists() && !old.exists());
    }

    #[test]
    fn launcher_rollback_keeps_live_file_when_backup_is_locked_then_retries() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("launcher-locked");
        let (t, n) = (d.join("WinRust.exe"), d.join("staged.exe"));
        fs::write(&t, "original").unwrap();
        fs::write(&n, "new").unwrap();
        let backup = swap_launcher(&n, &t).unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&backup).unwrap();
        assert!(restore_launcher(&t, backup.clone()).is_err());
        assert_eq!(fs::read_to_string(&t).unwrap(), "new");
        drop(lock);
        restore_launcher(&t, backup).unwrap();
        assert_eq!(fs::read_to_string(&t).unwrap(), "original");
    }

    #[test]
    fn launcher_rollback_never_substitutes_an_older_backup() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("launcher-missing");
        let (t, n) = (d.join("WinRust.exe"), d.join("staged.exe"));
        let older = d.join("WinRust.exe.old");
        fs::write(&older, "v1").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&older).unwrap();
        fs::write(&t, "v2").unwrap();
        fs::write(&n, "v3").unwrap();
        let backup = swap_launcher(&n, &t).unwrap();
        drop(lock);
        assert_eq!(fs::read_to_string(&backup).unwrap(), "v2");
        fs::remove_file(&backup).unwrap();
        assert!(restore_launcher(&t, backup).is_err());
        assert_eq!(fs::read_to_string(&t).unwrap(), "v3");
        assert_eq!(fs::read_to_string(&older).unwrap(), "v1");
    }

    #[test]
    fn the_newest_version_comes_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("newest");
        let (t, n) = (d.join("a.exe"), d.join("n"));
        fs::write(&n, "v3").unwrap();
        fs::write(&t, "v2").unwrap();
        fs::write(d.join("a.exe.old"), "v1").unwrap();
        fs::write(d.join("a.exe.older"), "not ours").unwrap();
        let runs = fs::OpenOptions::new().read(true).share_mode(1).open(d.join("a.exe.old")).unwrap(); // v1 cannot be deleted
        swap_all(&n, std::slice::from_ref(&t)).unwrap();
        fs::remove_file(&t).unwrap();
        recover(&t).unwrap();
        assert_eq!(fs::read_to_string(&t).unwrap(), "v2");
        drop(runs);
        swap_all(&n, std::slice::from_ref(&t)).unwrap();
        assert_eq!(olds(&t).len(), 1, "old ones are cleaned up");
        assert!(d.join("a.exe.older").exists());
    }

    #[test]
    fn all_targets_get_the_new_file_and_keep_the_old_one_aside() {
        let d = dir("ok");
        let (a, b, n) = (d.join("a.exe"), d.join("b.exe"), d.join("n"));
        fs::write(&a, "old").unwrap();
        fs::write(&b, "old").unwrap();
        fs::write(&n, "new").unwrap();
        swap_all(&n, &[a.clone(), b.clone()]).unwrap();
        assert_eq!((fs::read_to_string(&a).unwrap(), fs::read_to_string(&b).unwrap()), ("new".into(), "new".into()));
        assert_eq!(fs::read_to_string(d.join("a.exe.old")).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists());
    }

    #[test]
    fn a_failure_on_the_second_target_restores_the_first() {
        let d = dir("fail");
        let (a, b, n) = (d.join("a.exe"), d.join("b.exe"), d.join("n")); // b.exe does not exist: its rename fails
        fs::write(&a, "old").unwrap();
        fs::write(&n, "new").unwrap();
        assert!(swap_all(&n, &[a.clone(), b]).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists() && !d.join("b.exe.new").exists());
    }

    #[test]
    fn an_interrupted_swap_gets_its_exe_back() {
        let d = dir("cut");
        let t = d.join("a.exe");
        fs::write(with_ext(&t, "old"), "old").unwrap();
        recover(&t).unwrap();
        assert_eq!(fs::read_to_string(&t).unwrap(), "old");
        fs::write(with_ext(&t, "old"), "stale").unwrap();
        recover(&t).unwrap();
        assert_eq!(fs::read_to_string(&t).unwrap(), "old");
    }

    #[test]
    fn a_failed_copy_touches_nothing() {
        let d = dir("copy");
        let (a, n) = (d.join("a.exe"), d.join("n"));
        fs::write(&a, "old").unwrap();
        fs::write(&n, "new").unwrap();
        assert!(swap_all(&n, &[a.clone(), d.join("no-such-dir").join("b.exe")]).is_err());
        assert_eq!(fs::read_to_string(&a).unwrap(), "old");
        assert!(!d.join("a.exe.new").exists());
    }

}
