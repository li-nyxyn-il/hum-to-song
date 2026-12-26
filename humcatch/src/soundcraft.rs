//! SoundCraft: opening a tune in it, and its own connector made to work with the open window.
use anyhow::{Context, Result, bail};
use std::{io::{BufRead, Write}, net::{Ipv4Addr, SocketAddr, TcpStream}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

/// The folder SoundCraft is installed in: `SOUNDCRAFT_DIR`, or where its installer puts it.
fn folder() -> PathBuf {
    match std::env::var_os("SOUNDCRAFT_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(r"C:\Program Files\ArtCraft\SoundCraft"),
    }
}

fn program(name: &str) -> Result<PathBuf> {
    let path = folder().join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if !path.is_file() {
        bail!("SoundCraft wasn't found at {} (set SOUNDCRAFT_DIR to its folder)", path.display());
    }
    Ok(path)
}

fn detached(mut c: Command) -> Result<()> {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().context("SoundCraft didn't start")?;
    Ok(())
}

/// Opens a MIDI file in a SoundCraft window.
pub fn open(midi: &Path) -> Result<()> {
    let mut c = Command::new(program("soundcraft")?);
    c.arg(midi);
    detached(c)
}

fn listening(port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_millis(500)).is_ok()
}

/// Starts SoundCraft with its control port when no window is serving it yet.
fn ensure_open(port: u16) -> Result<()> {
    if listening(port) {
        return Ok(());
    }
    let mut c = Command::new(program("soundcraft")?);
    c.args(["--control", &port.to_string()]);
    detached(c)?;
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(40) {
        if listening(port) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    bail!("SoundCraft was started but isn't answering on port {port}")
}

/// Passes messages to SoundCraft's own connector, opening the window at the first tool call.
pub fn bridge(port: u16, input: impl BufRead) -> Result<()> {
    let mut server = Command::new(program("soundcraft-cli")?)
        .args(["mcp", "--connect", &port.to_string()])
        .stdin(Stdio::piped())
        .spawn()
        .context("SoundCraft's connector didn't start")?;
    let mut to = server.stdin.take().context("SoundCraft's connector has no input")?;
    for line in input.lines() {
        let line = line?;
        let calls = serde_json::from_str::<serde_json::Value>(&line).is_ok_and(|m| m["method"] == "tools/call");
        if calls && let Err(e) = ensure_open(port) {
            // SoundCraft's connector answers the call itself, saying it can't reach the window.
            eprintln!("humcatch: {e:#}");
        }
        writeln!(to, "{line}")?;
        to.flush()?;
    }
    drop(to);
    server.wait()?;
    Ok(())
}
