//! Per-user "Open with" registration for PDFs and ebooks — HKCU only, no
//! admin rights.
//!
//! Registers two ProgIDs (icon = the exe's embedded icon, open command = this
//! executable): `PaperView.Document` for PDFs and `PaperView.Book` for the
//! ebook formats — the same types the Linux desktop entry claims — and lists
//! them under each extension's `OpenWithProgIds`. PaperView also registers its
//! Capabilities under `RegisteredApplications`, so it shows up by name in
//! Settings › Default apps. Windows deliberately does not let programs seize
//! the *default* handler; "Make default" opens PaperView's own page there.
//! Everything is written with `reg.exe`, so it is transparent and trivially
//! undoable.

use std::os::windows::process::CommandExt;
use std::process::Command;

const CLASSES: &str = r"HKCU\Software\Classes";
const PDF_PROGID: &str = "PaperView.Document";
const BOOK_PROGID: &str = "PaperView.Book";
/// The name PaperView is listed under in Default apps.
const APP_NAME: &str = "PaperView";
const CAPABILITIES: &str = r"Software\PaperView\Capabilities";
const REGISTERED_APPS: &str = r"HKCU\Software\RegisteredApplications";
/// CREATE_NO_WINDOW — no console flash from a GUI app.
const NO_WINDOW: u32 = 0x0800_0000;

/// The ebook types, matching the Linux desktop entry's MIME types: EPUB,
/// Mobipocket/Kindle, FictionBook and comic book archives.
const BOOK_EXTS: &[&str] = &[".epub", ".mobi", ".prc", ".azw", ".azw3", ".fb2", ".cbz"];

fn reg(args: &[&str]) -> Result<(), String> {
    let status = Command::new("reg")
        .args(args)
        .creation_flags(NO_WINDOW)
        .status()
        .map_err(|e| format!("Could not run reg.exe: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "reg.exe {} failed (exit {:?})",
            args.first().copied().unwrap_or(""),
            status.code()
        ))
    }
}

fn set_default(key: &str, value: &str) -> Result<(), String> {
    reg(&["add", key, "/ve", "/d", value, "/f"])
}

fn set_value(key: &str, name: &str, value: &str) -> Result<(), String> {
    reg(&["add", key, "/v", name, "/d", value, "/f"])
}

/// Every extension and the ProgID it opens with.
fn all_types() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once((".pdf", PDF_PROGID)).chain(BOOK_EXTS.iter().map(|e| (*e, BOOK_PROGID)))
}

/// Registers this executable (from its current location) as a handler for
/// PDFs and ebooks.
pub fn register() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.display().to_string();
    let icon = format!("\"{exe}\",0");
    let open = format!("\"{exe}\" \"%1\"");
    for (progid, name) in [(PDF_PROGID, "PDF Document"), (BOOK_PROGID, "Ebook")] {
        let key = format!(r"{CLASSES}\{progid}");
        set_default(&key, &format!("{name} (PaperView)"))?;
        set_default(&format!(r"{key}\DefaultIcon"), &icon)?;
        set_default(&format!(r"{key}\shell\open\command"), &open)?;
    }
    let caps = format!(r"HKCU\{CAPABILITIES}");
    set_value(&caps, "ApplicationName", APP_NAME)?;
    set_value(
        &caps,
        "ApplicationDescription",
        "A calm, fast reader for PDFs and ebooks.",
    )?;
    set_value(&caps, "ApplicationIcon", &icon)?;
    for (ext, progid) in all_types() {
        reg(&["add", &format!(r"{CLASSES}\{ext}\OpenWithProgIds"), "/v", progid, "/f"])?;
        set_value(&format!(r"{caps}\FileAssociations"), ext, progid)?;
    }
    set_value(REGISTERED_APPS, APP_NAME, CAPABILITIES)?;
    notify_shell();
    Ok(())
}

/// Removes the registration (safe to call when not registered).
pub fn unregister() -> Result<(), String> {
    for progid in [PDF_PROGID, BOOK_PROGID] {
        let _ = reg(&["delete", &format!(r"{CLASSES}\{progid}"), "/f"]);
    }
    for (ext, progid) in all_types() {
        let key = format!(r"{CLASSES}\{ext}\OpenWithProgIds");
        let _ = reg(&["delete", &key, "/v", progid, "/f"]);
    }
    let _ = reg(&["delete", REGISTERED_APPS, "/v", APP_NAME, "/f"]);
    let _ = reg(&["delete", r"HKCU\Software\PaperView", "/f"]);
    notify_shell();
    Ok(())
}

/// Tells Explorer that file associations changed (refreshes icons).
fn notify_shell() {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(
            event: i32,
            flags: u32,
            item1: *const core::ffi::c_void,
            item2: *const core::ffi::c_void,
        );
    }
    const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, 0, std::ptr::null(), std::ptr::null());
    }
}

/// Windows doesn't let programs make themselves the default: register, then
/// open PaperView's page in Settings › Default apps so the reader can pick it
/// for each type (Windows 11 opens the app's own page; older builds the list).
pub fn make_default() -> Result<(), String> {
    register()?;
    Command::new("cmd")
        .args([
            "/C",
            "start",
            "",
            &format!("ms-settings:defaultapps?registeredAppUser={APP_NAME}"),
        ])
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Couldn't open Default apps: {e}"))?;
    Ok(())
}

/// Whether PDFs open with PaperView: the user's choice for `.pdf` (stored by
/// Explorer — readable, though only Windows itself may write it) names our
/// ProgID, and that ProgID still runs this executable.
pub fn is_default() -> bool {
    const CHOICE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.pdf";
    // Windows 11 24H2 keeps the choice in UserChoiceLatest; earlier builds in
    // UserChoice.
    let choice = read_hkcu(&format!(r"{CHOICE}\UserChoiceLatest\ProgId"), "ProgId")
        .or_else(|| read_hkcu(&format!(r"{CHOICE}\UserChoice"), "ProgId"));
    if choice.as_deref() != Some(PDF_PROGID) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    read_hkcu(&format!(r"Software\Classes\{PDF_PROGID}\shell\open\command"), "")
        .is_some_and(|cmd| {
            cmd.to_lowercase()
                .contains(&exe.display().to_string().to_lowercase())
        })
}

/// A string value under HKEY_CURRENT_USER (`name` "" = the key's default).
fn read_hkcu(key: &str, name: &str) -> Option<String> {
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x2;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut core::ffi::c_void,
            len: *mut u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, name) = (wide(key), wide(name));
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: NUL-terminated UTF-16 inputs; `len` is the buffer's byte size.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars]);
    Some(s.trim_end_matches('\0').to_string())
}
