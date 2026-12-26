//! The command line and the connector, run as the real program.
use crate::hum::{self, PLAIN};
use serde_json::{Value, json};
use std::{io::Write, path::Path, process::{Command, Output, Stdio}};

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    humcatch::audio::save_wav(&dir.path().join("ode.wav"), &hum::sing(hum::ODE, PLAIN, 48_000), 48_000).unwrap();
    humcatch::audio::save_wav(&dir.path().join("silence.wav"), &[0.0; 9000], 48_000).unwrap();
    std::fs::write(dir.path().join("broken.mp3"), b"not a song").unwrap();
    dir
}

fn program(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_humcatch-cli"));
    c.current_dir(dir).env("HUMCATCH_DIR", dir.join("tunes"));
    c
}

fn cli(dir: &Path, args: &[&str]) -> Output {
    program(dir).args(args).output().unwrap()
}

fn talk(dir: &Path, lines: &[String]) -> Vec<Value> {
    let mut child = program(dir).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn call(id: usize, name: &str, arguments: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}}).to_string()
}

#[test]
fn a_script_can_catch_correct_and_export_a_tune() {
    let dir = setup();
    let d = dir.path();
    let out = cli(d, &["transcribe", "ode.wav", "--name", "ode", "--json", "-o", "out.mid"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["summary"], "E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4 D4 D4");
    assert_eq!(std::fs::read(v["midi_path"].as_str().unwrap()).unwrap(), std::fs::read(d.join("out.mid")).unwrap());

    // A second tune of the same name is kept beside the first.
    assert!(cli(d, &["transcribe", "ode.wav", "--name", "ode"]).status.success());
    let ids: Value = serde_json::from_slice(&cli(d, &["list", "--json"]).stdout).unwrap();
    assert_eq!(ids["tunes"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect::<Vec<_>>(), ["ode-2", "ode"]);

    let v: Value = serde_json::from_slice(&cli(d, &["change", "ode", "--bpm", "90", "--note", "2=F#4", "--remove", "1", "--json"]).stdout).unwrap();
    assert_eq!((v["tune"]["bpm"].as_f64(), v["tune"]["notes"][0]["name"].as_str()), (Some(90.0), Some("F#4")));
    // Hearing it again undoes changes to notes, not the tempo that was set.
    let v: Value = serde_json::from_slice(&cli(d, &["change", "ode", "--small-steps", "true", "--json"]).stdout).unwrap();
    assert_eq!((v["tune"]["bpm"].as_f64(), v["tune"]["small_steps"].as_bool(), v["summary"].as_str().map(|s| &s[..5])), (Some(90.0), Some(true), Some("E4 E4")));
    let refused = cli(d, &["export", "out.mid"]);
    assert_eq!((refused.status.code(), refused.stdout.len()), (Some(1), 0));
}

#[test]
fn what_cannot_work_is_refused_and_leaves_nothing() {
    let dir = setup();
    let d = dir.path();
    for args in [
        &["transcribe", "silence.wav"][..],
        &["transcribe", "broken.mp3"],
        &["transcribe", "missing.wav"],
        &["transcribe", "ode.wav", "--name", "../out"],
        &["transcribe", "ode.wav", "--name", "CON"],
        &["transcribe", "ode.wav", "--bpm", "9000"],
        &["show"],
        &["show", "../.."],
    ] {
        let out = cli(d, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(out.stdout.is_empty() && !out.stderr.is_empty(), "{args:?}");
    }
    assert_eq!(std::fs::read_dir(d.join("tunes")).unwrap().count(), 0);
}

#[test]
fn an_agent_can_use_the_connector() {
    let dir = setup();
    let wav = dir.path().join("ode.wav");
    let replies = talk(
        dir.path(),
        &[
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}).to_string(),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}).to_string(),
            call(2, "transcribe", json!({"path": wav, "name": "ode"})),
            // One bad change: neither is made.
            call(3, "change_tune", json!({"bpm": 80, "set_notes": [{"number": 99, "to": "C4"}]})),
            call(4, "get_tune", json!({})),
            call(5, "transcribe", json!({"path": wav, "tempo": 90})),
            "nonsense".into(),
            json!({"jsonrpc": "2.0", "id": 6, "method": "no/such"}).to_string(),
        ],
    );
    assert_eq!(replies.iter().map(|r| r["id"].as_i64()).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), None, Some(6)]);
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 6);
    let tune = |i: usize| &replies[i]["result"]["structuredContent"]["tune"];
    assert_eq!(replies[3]["result"]["isError"], true);
    assert_eq!(tune(4), tune(2));
    assert_eq!(replies[5]["result"]["isError"], true, "a misspelled option must not be ignored");
    assert!(replies[6]["error"].is_object() && replies[7]["error"].is_object());
}

#[test]
fn listening_ends_after_the_tune_not_during_it() {
    let mut f = humcatch::device::Finished::default();
    let mut ends = |db: f32, seconds: f32| (0..(seconds * 10.0) as usize).any(|_| f.hears(db, 0.1));
    assert!(!ends(-70.0, 10.0), "before the hum");
    assert!(!ends(-20.0, 3.0));
    assert!(!ends(-65.0, 1.5), "a breath");
    assert!(!ends(-25.0, 3.0));
    assert!(ends(-65.0, 3.0));
}
