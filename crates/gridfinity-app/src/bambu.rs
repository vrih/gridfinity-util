//! Finds Bambu Studio and opens a file in it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Open `file` in Bambu Studio. Returns a short description of how it was opened.
pub fn open(file: &Path) -> Result<String, String> {
    if let Some(exe) = std::env::var_os("BAMBU_STUDIO").map(PathBuf::from) {
        return spawn(Command::new(&exe).arg(file)).map(|_| format!("Opened in {}", exe.display()));
    }
    open_platform(file)
}

fn spawn(cmd: &mut Command) -> Result<(), String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Run a command to completion, quietly, and report whether it succeeded.
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn succeeds(cmd: &mut Command) -> bool {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(target_os = "macos")]
fn open_platform(file: &Path) -> Result<String, String> {
    for app in ["BambuStudio", "Bambu Studio"] {
        if succeeds(Command::new("open").arg("-a").arg(app).arg(file)) {
            return Ok("Opened in Bambu Studio".into());
        }
    }
    Err("Couldn't find Bambu Studio in Applications".into())
}

#[cfg(target_os = "windows")]
fn open_platform(file: &Path) -> Result<String, String> {
    let mut candidates = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(dir) = std::env::var_os(var) {
            let dir = PathBuf::from(dir);
            candidates.push(dir.join("Bambu Studio").join("bambu-studio.exe"));
            candidates.push(dir.join("Programs").join("Bambu Studio").join("bambu-studio.exe"));
        }
    }
    match candidates.iter().find(|p| p.is_file()) {
        Some(exe) => spawn(Command::new(exe).arg(file)).map(|_| "Opened in Bambu Studio".into()),
        None => Err("Couldn't find Bambu Studio in Program Files".into()),
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_platform(file: &Path) -> Result<String, String> {
    for exe in ["bambu-studio", "BambuStudio", "bambustudio"] {
        if let Some(path) = which(exe) {
            return spawn(Command::new(path).arg(file)).map(|_| "Opened in Bambu Studio".into());
        }
    }
    let flatpak = "com.bambulab.BambuStudio";
    if which("flatpak").is_some() && succeeds(Command::new("flatpak").args(["info", flatpak])) {
        // --file-forwarding lets the sandboxed app read the file.
        return spawn(Command::new("flatpak").args(["run", "--file-forwarding", flatpak, "@@"]).arg(file).arg("@@"))
            .map(|_| "Opened in Bambu Studio".into());
    }
    Err("Couldn't find Bambu Studio (looked for bambu-studio on PATH and the Flatpak)".into())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn which(exe: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}
