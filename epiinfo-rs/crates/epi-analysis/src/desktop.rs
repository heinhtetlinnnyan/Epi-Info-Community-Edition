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

#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub targets: Vec<Vec<String>>,
    pub wait: bool,
}

impl Launch {
    pub fn description(&self) -> String {
        self.targets.iter().map(|words| words.iter().map(|word| format!("{word:?}")).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>().join(" or ")
    }

    pub fn spawn(&self, base: &std::path::Path) -> io::Result<std::process::Child> {
        let mut missing = None;
        for words in &self.targets {
            let (first,args) = words.split_first().ok_or_else(|| io::Error::other("EXECUTE needs a file or program"))?;
            let file = epi_data::resolve(base, first);
            let mut command;
            if file.is_file() {
                #[cfg(unix)]
                let executable = {
                    use std::os::unix::fs::PermissionsExt;
                    file.metadata()?.permissions().mode() & 0o111 != 0
                };
                #[cfg(not(unix))]
                let executable = file.extension().and_then(|s| s.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
                if executable {
                    command = Command::new(file.canonicalize()?);
                } else {
                    if !args.is_empty() { return Err(io::Error::other("A document takes no program arguments")); }
                    let opener = if cfg!(target_os="macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                    command = Command::new(opener);
                    command.arg(file.canonicalize()?);
                }
            } else {
                command = Command::new(first);
            }
            match command.args(args).current_dir(base).spawn() {
                Ok(child) => return Ok(child),
                Err(err) if err.kind() == io::ErrorKind::NotFound => missing = Some(err),
                Err(err) => return Err(err),
            }
        }
        Err(missing.unwrap_or_else(|| io::Error::other("No program found")))
    }

    pub fn run(&self, base: &std::path::Path) -> io::Result<()> {
        let mut child = self.spawn(base)?;
        if self.wait {
            let status = child.wait()?;
            if !status.success() { return Err(io::Error::other(format!("Program exited with {status}"))); }
        } else {
            std::thread::spawn(move || { let _ = child.wait(); });
        }
        Ok(())
    }
}
