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
