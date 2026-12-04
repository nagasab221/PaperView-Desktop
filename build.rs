//! Embeds the app icon (assets/app.rc) into paperview.exe on Windows.
//!
//! * MSVC toolchain: the Windows SDK's `rc.exe` (on PATH in a developer
//!   prompt, else found under Windows Kits) compiles a `.res`, which
//!   `link.exe` takes as is.
//! * GNU toolchain: GNU `windres` from `~/.cargo/gnu-binutils` (see
//!   docs/windows-gnu-cargo-config.toml) emits a COFF object. Its default
//!   preprocessor is `gcc -E`, which that setup lacks; app.rc has no
//!   directives, so `cat` does the job.
//!
//! No build dependencies: a missing tool only costs the icon, with a warning.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/paperview.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let embedded = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        msvc(&out)
    } else {
        gnu(&out)
    };
    match embedded {
        Ok(obj) => println!("cargo:rustc-link-arg-bins={}", obj.display()),
        Err(why) => println!("cargo:warning=exe icon not embedded: {why}"),
    }
}

fn msvc(out: &Path) -> Result<PathBuf, String> {
    let rc = find_rc().ok_or("rc.exe not found (install the Windows SDK)")?;
    let res = out.join("app.res");
    let ok = Command::new(&rc)
        .current_dir("assets")
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg("app.rc")
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(res).ok_or_else(|| format!("{} failed", rc.display()))
}

/// `rc.exe` on PATH, else the newest x64 one under Windows Kits\10\bin.
fn find_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)?
        .join(r"Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(kits)
        .ok()?
        .flatten()
        .map(|e| e.path().join(r"x64\rc.exe"))
        .filter(|p| p.exists())
        .collect();
    versions.sort();
    versions.pop()
}

fn gnu(out: &Path) -> Result<PathBuf, String> {
    let home = std::env::var("USERPROFILE").map_err(|_| "no USERPROFILE")?;
    let windres = format!("{home}\\.cargo\\gnu-binutils\\windres.exe");
    if !Path::new(&windres).exists() {
        return Err("windres not found".into());
    }
    let obj = out.join("app_res.o");
    let ok = Command::new(&windres)
        .current_dir("assets")
        .args(["--preprocessor=C:/Program Files/Git/usr/bin/cat.exe", "app.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    ok.then_some(obj).ok_or_else(|| "windres failed".into())
}
