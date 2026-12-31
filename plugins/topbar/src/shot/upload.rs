use super::*;

use super::capture::{screenshot_scope, window_shot};
use super::notice::{notice, notice_as};

/// What the last upload gave: the picture's address, or what went wrong.
pub(super) static UPLOADED: std::sync::Mutex<Option<Result<String, String>>> = std::sync::Mutex::new(None);

/// Uploads with Windows' own curl.exe on its own thread; `upload_notice` says how it went.
pub(super) fn send(expiry: shotup::Expiry, name: String, mime: &'static str, bytes: Vec<u8>) {
    let _ = (expiry, name, mime, bytes);
    if let Ok(mut u) = UPLOADED.lock() {
        *u = Some(Err("Upload is removed in this fork".into()));
    }
    unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 4, 0) };
}

/// The upload is going; the bar says so until the link or the error comes.
pub(crate) unsafe fn uploading_notice(bar: HWND) {
    say(bar, tr!("topbar.uploading_the_screenshot").to_string());
}

/// The upload is over: the address goes to the clipboard, and either way the bar says so.
pub(crate) unsafe fn upload_notice(bar: HWND) {
    let Some(result) = UPLOADED.lock().ok().and_then(|mut u| u.take()) else { return };
    let msg = match result {
        Ok(link) => {
            hist::set_text(bar, &link);
            trf!("topbar.uploaded_the_link_is_on_the_clipboard", link = link)
        }
        Err(e) => trf!("topbar.could_not_upload_the_screenshot", e = e),
    };
    say(bar, msg);
}

/// The clipper saved a region (its file is left in `clip::DONE`): say so above the bar for a moment.
pub(crate) unsafe fn clip_notice(bar: HWND) {
    let path = clip::DONE.lock().ok().and_then(|mut d| d.take()).unwrap_or_default();
    notice(bar, &path, saved_text(&path));
}

fn saved_text(path: &str) -> String {
    let n = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy();
    if n.is_empty() {
        tr!("topbar.screenshot_taken").to_string()
    } else {
        trf!("topbar.screenshot_saved_3", n = n)
    }
}

/// The screenshot folder got no file. Said whatever the confirmation setting is: the picture may be gone with the next copy.
pub(crate) unsafe fn unsaved_notice(bar: HWND, on_clipboard: bool) {
    let mut msg = tr!("topbar.could_not_save_the_screenshot_to_a_file").to_string();
    if on_clipboard {
        msg = msg + "\n" + tr!("topbar.copied_to_the_clipboard_2");
    }
    say(bar, msg);
}

/// A screen recording ended (how is left in `rec::DONE`): say so above the bar for a moment.
pub(crate) unsafe fn rec_notice(bar: HWND) {
    let Some(result) = rec::DONE.lock().ok().and_then(|mut d| d.take()) else { return };
    match result {
        Ok((path, why, no_mic)) => {
            let n = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
            let saved = if no_mic {
                trf!("topbar.saved_without_the_microphone", n = n)
            } else {
                trf!("topbar.recording_saved", n = n)
            };
            let mut text = match why {
                // it ended by itself: the file holds only what was recorded until then
                Some(e) => trf!("topbar.the_recording_broke_off", e = e) + "\n" + &saved,
                None => saved,
            };
            if crate::opt(crate::Opt::RecAutoCopy) != 0 && !crate::hist::copy_file(bar, &path) {
                text = format!("{text}\n{}", tr!("topbar.could_not_copy_it_to_the_clipboard"));
            }
            notice_as(bar, &path, text, true);
        }
        Err(e) => say(bar, trf!("topbar.could_not_record_the_screen", e = e)),
    }
}

/// A video only plays; a picture can be edited.
pub(super) fn is_video(file: &std::path::Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}

/// PrtSc pressed (`window`: with Alt): take the screenshot, then say so above the bar for a moment.
pub(crate) unsafe fn screenshot_notice(bar: HWND, window: bool) {
    match if window { window_shot() } else { screenshot_scope(prtsc_primary()) } {
        Some(path) => notice(bar, &path, saved_text(&path)),
        None => say(bar, tr!("topbar.could_not_take_a_screenshot").to_string()),
    }
}

pub(crate) unsafe fn say(bar: HWND, msg: String) {
    KillTimer(bar, 2);
    if show_tip(msg, crate::barmon::left() + crate::barmon::width() / 2, false) {
        SetTimer(bar, 6, 2500, None); // timer 6 hides the tip
    }
}
