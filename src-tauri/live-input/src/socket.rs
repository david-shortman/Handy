use std::{
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::Command,
    time::Duration,
};

use crate::{Link, Request, Response};

/// An app that hangs while taking text must not hang Handy.
const TIMEOUT: Duration = Duration::from_secs(1);

pub struct Socket(BufReader<UnixStream>);

impl Socket {
    /// Connects to the input method with this bundle ID.
    pub fn connect(bundle_id: &str) -> io::Result<Self> {
        let home = std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?;
        let stream = UnixStream::connect(
            Path::new(&home)
                .join("Library/Application Support")
                .join(bundle_id)
                .join("input.sock"),
        )?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        Ok(Self(BufReader::new(stream)))
    }
}

fn run(argument: &str) -> Option<String> {
    let home = std::env::var_os("HOME")?;
    let app = Path::new(&home).join("Library/Input Methods/HandyInput.app");
    let output = Command::new(app.join("Contents/MacOS/HandyInput"))
        .arg(argument)
        .output()
        .ok()?;
    let printed = String::from_utf8_lossy(&output.stdout);
    printed.lines().last().map(str::to_owned)
}

/// Has macOS restart the installed input method and reconnect it to the active
/// field. Does nothing if the user has not enabled it.
pub fn restart() {
    run("--restart");
}

/// `disabled`, `enabled` or `selected`; `None` if it is not installed.
pub fn status() -> Option<String> {
    run("--status")
}

impl Link for Socket {
    fn send(&mut self, request: &Request) -> io::Result<Response> {
        let mut line = serde_json::to_vec(request)?;
        line.push(b'\n');
        self.0.get_mut().write_all(&line)?;
        let mut reply = String::new();
        if self.0.read_line(&mut reply)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&reply)?)
    }
}
