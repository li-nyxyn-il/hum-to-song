# Hum to song

Hum a tune, get its notes and tempo, and turn it into a full, editable song in [SoundCraft](https://github.com/storytold/soundcraft) with Claude.
The app is general purpose, but the skill is pretty tailored to my specific use case so you may need to tinker with it a bit to get your desired output.

| Folder | What it is |
|---|---|
| `humcatch/` | **Humcatch**: a small, offline Windows app, command line and Claude connector that turns one hummed or sung voice into notes, a tempo and a MIDI file. Also holds the connector that lets Claude work in an open SoundCraft window. Rust. See its [README](humcatch/README.md) and [design](humcatch/docs/design.md). |
| `skill/hum-to-song/` | **The Claude skill**: how to go from a rough recording to a finished arrangement, with the Python tools that make the instruments, build the session, render it and check it. Start at [SKILL.md](skill/hum-to-song/SKILL.md). |
| `sounds/shentz.py` | The earthy instruments made for *Darkest Sun*: throat drone, low chorus, keening, gut fiddle, bone flute, hide drums and more. |
| `scripts/package.sh` | Builds the installable files. |

## Install

Get both files from the [latest release](../../releases/latest).

- **Humcatch.zip**: unzip it and run `humcatch.exe`. To give Claude the two connectors, open Claude's desktop app, then Settings > Desktop app > Extensions > Advanced settings > Install Extension, and choose `Humcatch.mcpb`, then `SoundCraft.mcpb`.
- **hum-to-song.skill**: add it to Claude as a skill.

## Work on it

    cd humcatch && cargo test                 # the engine, the connector and the command line
    skill/hum-to-song/scripts/setup.sh        # Linux: the tools the skill needs
    python3 skill/hum-to-song/examples/imaehir.py out
    scripts/package.sh                        # dist/hum-to-song.skill
    scripts/package.sh path/to/windows/build  # and dist/Humcatch.zip

`setup.sh` builds Humcatch and SoundCraft's command-line tool and installs free instrument sounds. It takes about six minutes the first time. For the Windows programs, run `cargo build --release` in `humcatch/` on Windows.

## Songs made with it

*Song of Imaehir* and *Darkest Sun*. The melody in `examples/imaehir.py` is its author's own: learn from the arrangement, but please don't reuse the tune.

## License

- **The code**, including the sounds in `sounds/`: [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. Use it, change it and share it, for anything.
- **The music**: the melody and arrangement of *Song of Imaehir* in `skill/hum-to-song/examples/imaehir.py` are © 2026 Casimir Quinn, under [CC BY-NC-ND 4.0](LICENSE-MUSIC). You may share them unchanged, with credit, for non-commercial use. The programming in that file is under the code license.

Songs you make with these tools are yours.
