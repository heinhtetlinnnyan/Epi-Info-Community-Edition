//! Desktop actions shared by Enter and Analysis.
use std::io;
use std::process::Command;

/// Play the desktop alert. The user controls volume and mute.
pub fn beep() -> io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" { fn MessageBeep(kind: u32) -> i32; }
        return if unsafe { MessageBeep(0) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) };
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let status = Command::new("afplay").arg("/System/Library/Sounds/Ping.aiff").status()?;
        #[cfg(not(target_os = "macos"))]
        let status = Command::new("canberra-gtk-play").args(["-i", "bell"]).status()
            .or_else(|_| Command::new("paplay").arg("/usr/share/sounds/freedesktop/stereo/bell.oga").status())?;
        if status.success() { Ok(()) } else { Err(io::Error::other("Desktop alert sound unavailable")) }
    }
}

/// Submit a report to the default printer. Current output is plain UTF-8 text.
pub fn print_report(file: Option<&std::path::Path>, text: &str) -> io::Result<()> {
    use std::io::Write;
    use std::process::Stdio;
    let mut command = Command::new("lp");
    if let Some(path) = file {
        if !path.is_file() { return Err(io::Error::new(io::ErrorKind::NotFound, path.display().to_string())); }
        command.arg(path.canonicalize()?);
    }
    let mut job = command.stdin(if file.is_some() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::null()).stderr(Stdio::piped()).spawn()
        .map_err(|err| io::Error::new(err.kind(), format!("Could not start the CUPS lp print client: {err}")))?;
    let written = job.stdin.take().map(|mut stdin| stdin.write_all(text.as_bytes())).transpose();
    let result = job.wait_with_output()?;
    if !result.status.success() { return Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned())); }
    written?;
    Ok(())
}
