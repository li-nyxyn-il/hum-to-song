---
name: hum-to-song
description: Turns a hummed, sung or whistled tune into a full, structured, mixed song, built as an editable session in SoundCraft (the ArtCraft audio workstation) with a rendered mix. Use this whenever the person shares a recording, MIDI file or Humcatch tune of their own melody and wants it made into music, arranged, orchestrated, given drums, instruments, structure or build-up, or made to sound like some style, band or era, even if they never say "SoundCraft" or "arrange". Also use it to revise such a song, to add instruments or sections, to clean up a rough vocal melody, or to make new instrument samples for SoundCraft.
---

# Hum to song

A rough hum goes in; a song with a beginning, a build and an end comes out, as a SoundCraft session the person can open and edit. The tune is theirs. Everything around it is yours to compose, so be bold with the arrangement and careful with the melody.

You can't hear. Say so once when you deliver, work from measurements, and treat the person's ears as the final test.

## Tools

Run `scripts/setup.sh [version]` first: about 6 minutes in a new workspace, so start it in the background and read on. The version is the SoundCraft on the person's computer (0.21.0 when this was written); a newer session file may not open in an older app. Everything lands in `~/.hum-to-song`, or the folder that `HUM_TO_SONG_HOME` names.

| Script | What it does |
|---|---|
| `scripts/phrases.py` | Hears recordings and lines up the phrases, so that rhythm and form show |
| `scripts/instruments.py` | Makes instrument samples: any General MIDI sound, a set of ancient instruments, or your own synthesis |
| `scripts/songkit.py` | Writes the arrangement, builds the SoundCraft session, renders it, and prints a check |
| `examples/imaehir.py` | A whole song made this way. Read it before writing your first; its tune belongs to its author, so don't reuse it |

If the person has the Humcatch connector, its `listen` tool records them directly and `transcribe` reads files on their computer.

## 1. Find the tune

Run `phrases.py` on every take. Singers slide, drift and mistime, so one line proves little. Read the lines against each other:

- **What repeats is the tune.** A note that appears once is a slip; one in the same place in most lines is meant. Mark real variants (a second pair of lines that climbs higher is a B line, not a mistake).
- **Get the metre from the gaps, not from the BPM estimate.** Pairs of short and long gaps at 1:2 mean 6/8 or a shuffle; even gaps mean 4/4 or 3/4. Count how many beats separate the starts of two lines: a whole number of bars settles it. Use `--bpm N` to see each note's place in eighths; when the numbers sit near whole ones, the tempo is right.
- **Trust the cleaner take.** Asking for "one slow, clear verse" is cheap and can overturn everything. In the first song made this way, a messy take looked like 3/4 at 132 and one clean verse showed plain 6/8 at 93.
- **Keep the feel.** If sung syllables fall short-long, the arrangement should lilt the same way.

Notes on the border between two keys go to the one that fits the scale and the other lines. If takes disagree, choose, and tell the person which note you weren't sure of.

Write the tune once as `(position in eighths, key, length)`, then make variations of it. Move it to a register that suits the instruments, usually an octave or so above a low hum.

## 2. Learn the style

Look up what the style is made of: instruments, metre, scale, whether it has chords at all, how it uses drums, how pieces are shaped. If the person links to audio, you can't listen to it, so read about it and say that you did. Borrow the vocabulary and the sound, never another song's melody or recording.

Then decide what plays each role: melody, answer, middle movement, bass or drone, pulse, colour. Six to fifteen tracks is plenty.

## 3. Make the instruments

SoundCraft has `subtractive_synth`, `drum_synth` and `sampler`. The Sampler plays one sample per track across the keyboard, which is enough for almost anything: `Kit.gm()` for recorded instruments, `Kit.ancient()` for lyre, reed pipe, panpipe, horn, frame drum, sistrum and more, or synthesis for what neither has. Sample near the middle of the part. Solo wind and strings are where samples sound most artificial, so give them slow attacks, late vibrato, breath noise, ornaments and long endings, and say which ones real recordings would improve.

## 4. Arrange

Read `references/arranging.md` before writing. The short version: give each section one job and one new thing, start with almost nothing, drop to near silence before the biggest moment, and end by returning to the start. Let phrases die away instead of stopping: call `song.fading()` for each melody instrument unless the style is tight. Write it as a Python file like the example, so that every later change is a small edit and a re-render.

## 5. Render, check, fix

`song.render('out')` prints a check. Read it every time, because it's your only hearing:

- **Sections:** the MIX row should tell the story: quiet, building, a dip, the peak. About -20 LUFS for a solo opening and -14 for a full finale works well.
- **Balance:** the melody should sit 2 to 6 dB above any one accompanying part in its section. Percussion at -40 is inaudible; rattles and rims want about -26 to -32.
- **Tone:** 2 to 8 kHz more than about 22 dB down sounds dull; 60 to 120 Hz above about -3 outside a drum solo sounds boomy.
- **Holes:** near-silent moments you didn't write mean clipped notes or an empty section.
- **Sustained parts:** a drone or pad should hold a similar level in every section where you wrote it. One that is several dB lower somewhere may be dying early.
- **Abrupt endings:** the check names tracks whose notes may stop like a switch. Fix them unless the style wants it.

Then prove that the tune survived: cut the melody's stem to one section, run it through `phrases.py`, and compare it with the tune you started from.

Use `render(stems=False)` while only notes are changing; stems take most of the time.

## 6. Deliver

1. Make an MP3 of the mix with ffmpeg (`-b:a 256k`) and send it, so they can listen at once.
2. Put the whole session folder (the `.scraft` file, `Audio Files` and `Sample credits.txt`) on their computer. Ask for a folder such as Music if none is connected.
3. Open it with the SoundCraft connector. Check first with `inspect_session`: if `dirty` is true or it holds their work, ask before opening over it.

See `references/soundcraft.md` for the connector, and for traps in SoundCraft itself.

Tell them the shape of the song with times, what you were unsure of, that you couldn't hear it, and one question about what stands out. Never describe how it sounds as though you had listened.

## Revising

Keep the song's Python file with the session folder so that a later chat can pick it up. If the person has edited the session in SoundCraft, a re-render would lose their changes, so ask, or make the change in their open session through the connector.
