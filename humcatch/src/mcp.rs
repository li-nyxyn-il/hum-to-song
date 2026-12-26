//! The connector: Model Context Protocol over standard input and output, one JSON message a line.
use crate::{device, library::{self, Library, Saved}, tune::{How, Snap}};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::{BufRead, Write}, path::PathBuf};

/// Clients commonly give up on a tool after a minute.
const MAX_LISTEN: f32 = 45.0;

/// A key as a MIDI number, or a name such as F#4 or Bb3 (middle C is C4).
pub fn parse_key(text: &str) -> Result<u8> {
    let bad = || anyhow::anyhow!("{text:?} isn't a note: use a name such as F#4, or a MIDI number from 0 to 127");
    if let Ok(n) = text.parse::<u8>() {
        return if n < 128 { Ok(n) } else { Err(bad()) };
    }
    let mut chars = text.chars();
    let class = match chars.next().map(|c| c.to_ascii_uppercase()) {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => return Err(bad()),
    };
    let rest = chars.as_str();
    let (bend, octave) = if let Some(o) = rest.strip_prefix(['#', '♯']) {
        (1, o)
    } else if let Some(o) = rest.strip_prefix(['b', '♭']) {
        (-1, o)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok().filter(|o| (-1..=9).contains(o)).ok_or_else(bad)?;
    u8::try_from((octave + 1) * 12 + class + bend).ok().filter(|k| *k < 128).ok_or_else(bad)
}

/// The changes the command line and the connector can make to a saved tune.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    #[serde(default = "last")]
    pub id: String,
    pub bpm: Option<f32>,
    pub snap: Option<Snap>,
    /// Hears the recording again first.
    pub small_steps: Option<bool>,
    #[serde(default)]
    pub set_notes: Vec<SetNote>,
    /// Counted from 1, as the tune was before this change.
    #[serde(default)]
    pub remove_notes: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetNote {
    pub number: usize,
    pub to: String,
}

fn last() -> String {
    "last".into()
}

/// Applies every change or, when one is wrong, none.
pub fn change(library: &Library, c: Changes) -> Result<Saved> {
    let mut saved = library.get(&c.id)?;
    if let Some(small_steps) = c.small_steps {
        saved.rehear(small_steps)?;
    }
    let index = |n: usize| n.checked_sub(1).context("notes are counted from 1");
    if let Some(bpm) = c.bpm {
        saved.tune.set_bpm(bpm)?;
    }
    if let Some(snap) = c.snap {
        saved.tune.set_snap(snap);
    }
    for s in &c.set_notes {
        saved.tune.set_key(index(s.number)?, parse_key(&s.to)?)?;
    }
    let mut gone = c.remove_notes;
    gone.sort_unstable();
    gone.dedup();
    for n in gone.into_iter().rev() {
        saved.tune.remove(index(n)?)?;
    }
    library.save(&saved)?;
    Ok(saved)
}

fn tools() -> Value {
    let snap = json!({"type": "string", "enum": ["off", "quarter", "eighth", "sixteenth"], "description": "How closely notes are moved to the beat. Default sixteenth; off keeps the exact timing."});
    let bpm = json!({"type": "number", "minimum": 40, "maximum": 240, "description": "The tempo, when known. Left out, it is estimated."});
    let name = json!({"type": "string", "description": "A name for the tune: letters, digits, spaces, - and _."});
    let steps = json!({"type": "boolean", "description": "Keep small steps in pitch (under a semitone) as separate notes instead of correcting them. Default false. Turn it on when the person says subtle note changes are missing; it can add notes they didn't mean."});
    let id = json!({"type": "string", "description": "A tune's id, or \"last\" (the default) for the newest."});
    json!([
        {"name": "listen", "description": "Record the person humming, singing or whistling through this computer's microphone, then return the tune. It records at once and stops by itself 2.5 seconds after they go quiet, so tell them to start humming before calling it.",
         "inputSchema": {"type": "object", "additionalProperties": false, "properties": {"max_seconds": {"type": "number", "minimum": 2, "maximum": MAX_LISTEN, "description": "Default 30."}, "bpm": bpm, "snap": snap, "small_steps": steps, "name": name}},
         "annotations": {"title": "Listen to a hum", "readOnlyHint": false, "destructiveHint": false}},
        {"name": "transcribe", "description": "Turn an audio file of one voice or one instrument playing single notes (WAV, MP3, FLAC, OGG, M4A) into notes, tempo and a MIDI file. Not for chords or full songs. The result's midi_path can be imported into SoundCraft with file.import_midi.",
         "inputSchema": {"type": "object", "additionalProperties": false, "required": ["path"], "properties": {"path": {"type": "string", "description": "Full path of the audio file."}, "bpm": bpm, "snap": snap, "small_steps": steps, "name": name}},
         "annotations": {"title": "Transcribe a recording", "readOnlyHint": false, "destructiveHint": false}},
        {"name": "list_tunes", "description": "The saved tunes, newest first.",
         "inputSchema": {"type": "object", "additionalProperties": false, "properties": {"limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "Default 20."}}},
         "annotations": {"title": "List tunes", "readOnlyHint": true}},
        {"name": "get_tune", "description": "One saved tune: notes, tempo, likely key and file paths.",
         "inputSchema": {"type": "object", "additionalProperties": false, "properties": {"id": id}},
         "annotations": {"title": "Get a tune", "readOnlyHint": true}},
        {"name": "change_tune", "description": "Correct a saved tune and rewrite its MIDI file: set the tempo (halve or double it when the estimate is off by two), the snap, or single notes. If any change is wrong, none is made.",
         "inputSchema": {"type": "object", "additionalProperties": false, "properties": {"id": id, "bpm": bpm, "snap": snap,
            "small_steps": {"type": "boolean", "description": "Hear the recording again, keeping small steps in pitch as notes (true) or correcting them (false). Undoes earlier changes to single notes."},
            "set_notes": {"type": "array", "items": {"type": "object", "additionalProperties": false, "required": ["number", "to"], "properties": {"number": {"type": "integer", "minimum": 1, "description": "Which note, counted from 1."}, "to": {"type": "string", "description": "Such as F#4 (middle C is C4) or a MIDI number."}}}},
            "remove_notes": {"type": "array", "items": {"type": "integer", "minimum": 1}, "description": "Notes to take out, counted from 1 before this change."}}},
         "annotations": {"title": "Correct a tune", "readOnlyHint": false, "destructiveHint": false}},
        {"name": "export_midi", "description": "Copy a tune's MIDI file somewhere else. Not needed for SoundCraft: import midi_path directly.",
         "inputSchema": {"type": "object", "additionalProperties": false, "required": ["path"], "properties": {"id": id, "path": {"type": "string", "description": "Full path for the .mid file."}, "replace": {"type": "boolean", "description": "Write over an existing file. Default false."}}},
         "annotations": {"title": "Export MIDI", "readOnlyHint": false, "destructiveHint": true}},
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listen {
    max_seconds: Option<f32>,
    bpm: Option<f32>,
    #[serde(default)]
    snap: Snap,
    #[serde(default)]
    small_steps: bool,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Transcribe {
    path: PathBuf,
    bpm: Option<f32>,
    #[serde(default)]
    snap: Snap,
    #[serde(default)]
    small_steps: bool,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Get {
    #[serde(default = "last")]
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    #[serde(default = "last")]
    id: String,
    path: PathBuf,
    #[serde(default)]
    replace: bool,
}

fn call(library: &Library, tool: &str, args: Value) -> Result<Value> {
    Ok(match tool {
        "listen" => {
            let a: Listen = serde_json::from_value(args)?;
            let (mono, rate) = device::listen(a.max_seconds.unwrap_or(30.0).clamp(2.0, MAX_LISTEN))?;
            library.add(&mono, rate, a.name.as_deref(), How { bpm: a.bpm, snap: a.snap, small_steps: a.small_steps })?.to_json()
        }
        "transcribe" => {
            let a: Transcribe = serde_json::from_value(args)?;
            library.transcribe(&a.path, a.name.as_deref(), How { bpm: a.bpm, snap: a.snap, small_steps: a.small_steps })?.to_json()
        }
        "list_tunes" => {
            let a: List = serde_json::from_value(args)?;
            json!({"tunes": list(library, a.limit.unwrap_or(20))?})
        }
        "get_tune" => library.get(&serde_json::from_value::<Get>(args)?.id)?.to_json(),
        "change_tune" => change(library, serde_json::from_value(args)?)?.to_json(),
        "export_midi" => {
            let a: Export = serde_json::from_value(args)?;
            json!({"path": library::export(&library.get(&a.id)?, &a.path, a.replace)?})
        }
        other => bail!("there is no tool called {other}"),
    })
}

/// The newest tunes in short form. One that can't be read is listed with why.
pub fn list(library: &Library, limit: usize) -> Result<Vec<Value>> {
    let short = |id: String| match library.get(&id) {
        Ok(s) => json!({"id": id, "summary": s.tune.names(), "bpm": crate::tune::short(&s.tune.bpm, serde_json::value::Serializer).unwrap_or_default(), "likely_key": s.tune.likely_key, "midi_path": s.midi()}),
        Err(e) => json!({"id": id, "error": format!("{e:#}")}),
    };
    Ok(library.ids()?.into_iter().take(limit).map(short).collect())
}

/// The reply to one message, or none for a notification.
fn reply(library: &Library, line: &str) -> Option<Value> {
    let fail = |id: Value, code: i32, message: &str| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
    let Ok(message) = serde_json::from_str::<Value>(line) else { return fail(Value::Null, -32700, "not JSON") };
    let id = message.get("id").cloned();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return if id.is_some() && message.get("result").is_some() { None } else { fail(id.unwrap_or(Value::Null), -32600, "not a request") };
    };
    let id = id?;
    let params = &message["params"];
    let result = match method {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "humcatch", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Turns a hummed tune into notes, tempo and a MIDI file. The tempo is an estimate: when bpm_confidence is low, or the person says it feels twice too fast or slow, set it with change_tune. Note names use C4 for middle C; SoundCraft shows the same key as C3."
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let args = params.get("arguments").filter(|a| !a.is_null()).cloned().unwrap_or_else(|| json!({}));
            match call(library, params["name"].as_str().unwrap_or_default(), args) {
                Ok(v) => json!({"content": [{"type": "text", "text": v.to_string()}], "structuredContent": v}),
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            }
        }
        _ => return fail(id, -32601, "unknown method"),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn serve(library: &Library, input: impl BufRead, mut output: impl Write) -> Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(r) = reply(library, &line) {
            writeln!(output, "{r}")?;
            output.flush()?;
        }
    }
    Ok(())
}
