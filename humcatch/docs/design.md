# Design

**Goal:** hum a tune and get back notes and a tempo that can be used, by hand or by an agent. Lightweight, offline, no model downloads.

**Not goals:** chords, full mixes, drums, a web or phone version, sheet music.

## Choices

| Considered | Why or why not |
|---|---|
| One Rust engine with a window, a command line and a connector (chosen) | Small, nothing to install, and agents get exactly what the window gets |
| A web page | Agents can't use it |
| Improving SoundCraft's own detector | Needs a whole audio workstation open to catch a tune; may come later |
| A neural transcriber | Large downloads for a one-voice problem |

## How a hum becomes a tune

1. `audio`: any common file or the microphone, to mono 16 kHz.
2. `pitch`: every 10 ms, the lags at which the sound repeats (YIN), then the smoothest path through them, so one bad moment can't jump an octave.
3. `notes`: the best fit of steady notes to that wavering line. Starting a note has a price, so vibrato and slides stay inside one. Sweeps between notes and blips octaves away are dropped. A dip in loudness splits a repeated note. The key for each note is chosen while following how far off pitch the voice is, which may drift slowly, and leaning to the scale the tune fits best.
   With `small_steps`, softer dips and smaller held shifts also split notes, and a clear shift isn't written as the same key twice. The scale and offset still come from the ordinary reading.
4. `tempo`: the beat whose multiples best explain the gaps between notes, leaning to 100 BPM. Each gap is snapped on its own, so one slow bar doesn't shift the rest.
5. `tune`, `midi`, `library`: the result, its MIDI file, and where both are kept.

`tune.json` keeps the times as sung, so tempo and snap can be changed at any time without loss.

## SoundCraft

SoundCraft already has a connector (`soundcraft-cli mcp`). `soundcraft` passes messages to it and makes sure a window is open to receive them. In 0.21.0 the control port has no password; it only accepts connections from this computer.
