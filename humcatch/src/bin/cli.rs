use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use humcatch::{device, library::{self, Library, Saved}, mcp, soundcraft, tune::{How, Snap}};
use std::{io::Write, path::PathBuf, process::ExitCode};

/// Hum a tune, get back its notes, tempo and a MIDI file.
///
/// Tunes are saved in Documents/Humcatch, or the folder HUMCATCH_DIR names.
/// Results go to standard output and errors to standard error; the exit code is 0, 1 (failed) or 2 (wrong usage).
#[derive(Parser)]
#[command(name = "humcatch-cli", version)]
struct Cli {
    /// Print results as JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Hearing {
    #[command(flatten)]
    how: How,
    /// A name for the tune
    #[arg(long)]
    name: Option<String>,
    /// Also write the MIDI file here
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Let --output write over an existing file
    #[arg(long)]
    replace: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Turn an audio file into a tune
    Transcribe {
        file: PathBuf,
        #[command(flatten)]
        how: Hearing,
    },
    /// Record from the microphone until you stop humming
    Listen {
        /// The longest to record
        #[arg(long, default_value_t = 60.0)]
        max_seconds: f32,
        #[command(flatten)]
        how: Hearing,
    },
    /// List saved tunes, newest first
    List {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Show a saved tune
    Show {
        #[arg(default_value = "last")]
        id: String,
    },
    /// Correct a saved tune
    Change {
        #[arg(default_value = "last")]
        id: String,
        #[arg(long)]
        bpm: Option<f32>,
        #[arg(long, value_enum)]
        snap: Option<Snap>,
        /// Hear the recording again, keeping small steps in pitch (true) or correcting them (false)
        #[arg(long)]
        small_steps: Option<bool>,
        /// Change a note, such as 3=F#4 (counted from 1; middle C is C4)
        #[arg(long = "note", value_parser = parse_note)]
        notes: Vec<(usize, String)>,
        /// Take out a note (counted from 1)
        #[arg(long)]
        remove: Vec<usize>,
    },
    /// Copy a tune's MIDI file somewhere
    Export {
        path: PathBuf,
        #[arg(long, default_value = "last")]
        id: String,
        #[arg(long)]
        replace: bool,
    },
    /// Open a tune in SoundCraft
    Open {
        #[arg(default_value = "last")]
        id: String,
    },
    /// Serve Humcatch's tools to an AI agent (MCP over standard input and output)
    Mcp,
    /// Serve SoundCraft's tools to an AI agent, in a SoundCraft window it opens when needed
    Soundcraft {
        #[arg(long, default_value_t = 7801)]
        port: u16,
    },
}

fn parse_note(s: &str) -> Result<(usize, String), String> {
    let (n, to) = s.split_once('=').ok_or("write it as NUMBER=NOTE, such as 3=F#4")?;
    mcp::parse_key(to).map_err(|e| e.to_string())?;
    Ok((n.parse().map_err(|_| format!("{n:?} isn't a note number"))?, to.into()))
}

/// Prints all at once. Whoever reads this may stop early (`| head`); that isn't a failure.
fn print(text: &str) -> Result<()> {
    match writeln!(std::io::stdout(), "{text}") {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(()),
    }
}

fn show(s: &Saved, json: bool) -> Result<()> {
    if json {
        return print(&s.to_json().to_string());
    }
    let t = &s.tune;
    let key = t.likely_key.as_ref().map(|k| format!(", likely {k}")).unwrap_or_default();
    let mut out = format!("{}\n\n{} BPM ({:?} confidence){key}\n\n  #  note    beat  length\n", t.names(), t.bpm, t.bpm_confidence);
    for (i, n) in t.notes.iter().enumerate() {
        out += &format!("{:>3}  {:<4} {:>7.2} {:>7.2}\n", i + 1, n.name, n.beat + 1.0, n.beats);
    }
    print(&format!("{out}\nSaved as {}\n{}", s.id, s.midi().display()))
}

fn run(cli: Cli) -> Result<()> {
    if let Command::Soundcraft { port } = cli.command {
        return soundcraft::bridge(port, std::io::stdin().lock());
    }
    let library = Library::open_default()?;
    let hear = |mono: Vec<f32>, rate, how: Hearing| -> Result<()> {
        // Checked first: a refused output shouldn't cost a hum.
        if let Some(o) = how.output.as_ref().filter(|o| o.exists() && !how.replace) {
            anyhow::bail!("{} already exists (--replace writes over it)", o.display());
        }
        let saved = library.add(&mono, rate, how.name.as_deref(), how.how)?;
        if let Some(o) = &how.output {
            library::export(&saved, o, how.replace)?;
        }
        show(&saved, cli.json)
    };
    match cli.command {
        Command::Transcribe { file, how } => {
            let (mono, rate) = humcatch::audio::load(&file)?;
            hear(mono, rate, how)?;
        }
        Command::Listen { max_seconds, how } => {
            eprintln!("Listening... hum now, and stop when you're done.");
            let (mono, rate) = device::listen(max_seconds.clamp(2.0, humcatch::audio::MAX_SECONDS as f32))?;
            hear(mono, rate, how)?;
        }
        Command::List { limit } => {
            let tunes = mcp::list(&library, limit)?;
            if cli.json {
                print(&serde_json::json!({"tunes": tunes}).to_string())?;
            } else {
                let line = |t: serde_json::Value| format!("{}  {} BPM  {}", t["id"].as_str().unwrap_or(""), t["bpm"], t["summary"].as_str().or(t["error"].as_str()).unwrap_or(""));
                print(&tunes.into_iter().map(line).collect::<Vec<_>>().join("
"))?;
            }
        }
        Command::Show { id } => show(&library.get(&id)?, cli.json)?,
        Command::Change { id, bpm, snap, small_steps, notes, remove } => {
            let set_notes = notes.into_iter().map(|(number, to)| mcp::SetNote { number, to }).collect();
            show(&mcp::change(&library, mcp::Changes { id, bpm, snap, small_steps, set_notes, remove_notes: remove })?, cli.json)?;
        }
        Command::Export { path, id, replace } => {
            let path = library::export(&library.get(&id)?, &path, replace)?;
            print(&if cli.json { serde_json::json!({"path": path}).to_string() } else { path.display().to_string() })?;
        }
        Command::Open { id } => soundcraft::open(&library.get(&id)?.midi())?,
        Command::Mcp => mcp::serve(&library, std::io::stdin().lock(), std::io::stdout().lock())?,
        Command::Soundcraft { .. } => {}
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("humcatch: {e:#}");
            ExitCode::FAILURE
        }
    }
}
