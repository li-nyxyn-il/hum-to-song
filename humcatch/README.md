# Humcatch

Hum a tune, get back its notes, tempo and a MIDI file. Runs offline; nothing leaves the computer.

## Window

Run `humcatch.exe`. Press **Record**, hum, press **Stop**. Separate syllables ("da da da") read better than one long "mmm".

- **Half / Double / Tap** fix the tempo. A hum can fairly be counted at two speeds, so check this first.
- Drag a note up or down to change it, or use the arrow keys and Delete. Click elsewhere to let go of it.
- **Keep small steps** writes small shifts in pitch as notes. It is off to begin with, so Humcatch corrects them; turn it on when a tune's subtle changes go missing. It listens again, so notes you changed by hand are reset.
- **Open in SoundCraft** opens the MIDI file there. **Save MIDI as...** puts it anywhere.
- Keys: R record, Space play, T tap.

Tunes are kept in `Documents\Humcatch`, one folder each: `hum.wav`, `tune.json` and the `.mid` file. Set `HUMCATCH_DIR` to keep them elsewhere.

Humcatch calls middle C (MIDI 60) C4. SoundCraft calls the same key C3; the notes are the same.

## Scripts

    humcatch-cli listen --json
    humcatch-cli transcribe idea.m4a --bpm 90 --snap eighth -o idea.mid
    humcatch-cli change last --bpm 72 --note 3=F#4
    humcatch-cli change last --small-steps true
    humcatch-cli list --json

Results go to standard output, errors to standard error. Exit codes: 0 worked, 1 failed, 2 wrong usage. Nothing is saved when no tune is heard, and files are never replaced without `--replace`.

## Agents

- `humcatch-cli mcp` serves `listen`, `transcribe`, `list_tunes`, `get_tune`, `change_tune` and `export_midi`.
- `humcatch-cli soundcraft` serves SoundCraft's own tools in an open window, on port 7801. It starts SoundCraft at the first tool call when no window is answering there. A window opened the ordinary way doesn't answer, so a second one opens. While that window is open, any program on this computer can control it. Set `SOUNDCRAFT_DIR` if SoundCraft isn't in `C:\Program Files\ArtCraft\SoundCraft`.

`Humcatch.mcpb` and `SoundCraft.mcpb` install these two in Claude's desktop app. For another client:

    {"mcpServers": {
      "humcatch": {"command": "C:\\path\\to\\humcatch-cli.exe", "args": ["mcp"]},
      "soundcraft": {"command": "C:\\path\\to\\humcatch-cli.exe", "args": ["soundcraft"]}}}

## Limits

One voice, or one instrument playing single notes. No chords or full songs. Triplets and 3/4 time aren't detected: the notes are right, but the bars will be counted in four.

## Building

`cargo build --release`, and `cargo test` for the tests. How it works is in `docs/design.md`.
