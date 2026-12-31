use std::path::Path;

pub const MEDIA_EXTS: &[&str] = &[
    ".mp4", ".mkv", ".mov", ".avi", ".webm", ".m4v", ".mp3", ".wav", ".m4a", ".ogg", ".flac",
    ".aac",
];

#[derive(Debug, Clone)]
pub struct ShellStatus {
    pub classic_installed: bool,
    pub exe_path: Option<String>,
}

pub fn platform_name() -> &'static str {
    std::env::consts::OS
}

#[cfg(windows)]
pub fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
pub fn attach_parent_console() {}

#[cfg(windows)]
pub fn install_classic_shell(exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let exe_str = exe.to_string_lossy();
    let reg = |args: &[&str]| -> Result<(), String> {
        let out = Command::new("reg")
            .args(args)
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).to_string());
        }
        Ok(())
    };

    for ext in MEDIA_EXTS {
        let base = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\RySRT");
        reg(&["add", &base, "/v", "MUIVerb", "/d", "RySRT", "/f"])?;
        reg(&["add", &base, "/v", "SubCommands", "/d", "", "/f"])?;
        reg(&[
            "add",
            &base,
            "/v",
            "Icon",
            "/d",
            &format!("\"{exe_str}\",0"),
            "/f",
        ])?;

        let gen_key = format!(r"{base}\shell\01_generate");
        reg(&["add", &gen_key, "/ve", "/d", "Generate subtitles", "/f"])?;
        reg(&[
            "add",
            &format!(r"{gen_key}\command"),
            "/ve",
            "/d",
            &format!("\"{exe_str}\" generate \"%1\" --compact"),
            "/f",
        ])?;

        let fa = format!(r"{base}\shell\02_generate_fa");
        reg(&["add", &fa, "/ve", "/d", "Generate Persian subtitles", "/f"])?;
        reg(&[
            "add",
            &format!(r"{fa}\command"),
            "/ve",
            "/d",
            &format!("\"{exe_str}\" generate \"%1\" --language fa --compact"),
            "/f",
        ])?;

        let open = format!(r"{base}\shell\03_open");
        reg(&["add", &open, "/ve", "/d", "Open in RySRT", "/f"])?;
        reg(&[
            "add",
            &format!(r"{open}\command"),
            "/ve",
            "/d",
            &format!("\"{exe_str}\" \"%1\""),
            "/f",
        ])?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn remove_classic_shell() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    for ext in MEDIA_EXTS {
        let base = format!(r"HKCU\Software\Classes\SystemFileAssociations\{ext}\shell\RySRT");
        let _ = Command::new("reg")
            .args(["delete", &base, "/f"])
            .creation_flags(0x08000000)
            .output();
    }
    Ok(())
}

#[cfg(windows)]
pub fn detect_classic_shell() -> ShellStatus {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let key =
        r"HKCU\Software\Classes\SystemFileAssociations\.mp4\shell\RySRT\shell\01_generate\command";
    let out = Command::new("reg")
        .args(["query", key, "/ve"])
        .creation_flags(0x08000000)
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let txt = String::from_utf8_lossy(&o.stdout).to_string();
            ShellStatus {
                classic_installed: true,
                exe_path: Some(txt.trim().to_string()),
            }
        }
        _ => ShellStatus {
            classic_installed: false,
            exe_path: None,
        },
    }
}

#[cfg(not(windows))]
pub fn install_classic_shell(_exe: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn remove_classic_shell() -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn detect_classic_shell() -> ShellStatus {
    ShellStatus {
        classic_installed: false,
        exe_path: None,
    }
}
