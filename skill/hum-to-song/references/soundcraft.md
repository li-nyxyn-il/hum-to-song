# SoundCraft notes

Checked against 0.21.0. The source is at https://github.com/storytold/soundcraft; after setup it's in `~/.hum-to-song/soundcraft`, and `soundcraft-cli commands` and `soundcraft-cli describe COMMAND` list what it can do.

## Traps (songkit already avoids these)

- **Clip lengths are worked out at the opening tempo.** With tempo changes, `midi.new_clip` with `length` stops early and cuts notes off, leaving a hole at the end of each section. Give `start` and `end` instead.
- **A master track gets a number:** "Master" becomes "Master 1". Address tracks by the id that `track.new` returns.
- **Tempo is in quarter notes** in every metre. A dotted-quarter pulse of 62 in 6/8 is 93.
- **The Sampler holds one sample.** Loading another replaces it. Drums need a track per stroke.
- **Middle C is C3 in SoundCraft** and C4 in Humcatch and songkit. The keys are the same.
- Notes play only inside their clip, so a pick-up belongs to the section before.
- MIDI import takes the notes, tempo and metre, and ignores the key signature.

## On the person's computer

Their SoundCraft connector works in a window that it opens itself (`inspect_session`, `open_session`, `execute`, `batch`, `screenshot`, `bounce_mix`). A window they opened the ordinary way isn't the one you control.

For small changes to an open session, use the connector: `midi.notes {clip}` lists notes, `midi.note_add` and `midi.note_delete` change them, `mix.volume`, `mix.insert_params` and `mix.send_level` adjust the mix. Undo works, and nothing is saved until `session.save`. For a new arrangement, build here and copy the session over: typing hundreds of notes through a connector is slow and easy to get wrong.

The session folder can be moved anywhere, as long as `Audio Files` stays beside the `.scraft` file.

## Copying files over

Copy the session folder to the outputs folder first, then commit each file by its full path; missing folders are created. A file only just written can take a few seconds to be readable, so pause first.

## Sounds and licences

The SoundFonts used are MIT-licensed, so songs made with them can be sold; keep `Sample credits.txt` with the session. If you bring in samples from anywhere else, check the licence allows it and add it to that file.
