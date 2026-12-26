//! Hum a tune, get back its notes, tempo and a MIDI file.
//!
//! audio -> [`pitch`] (a pitch every 10 ms) -> [`notes`] (held notes) -> [`tempo`] (beats) -> [`tune`].
pub mod audio;
pub mod device;
pub mod library;
pub mod mcp;
pub mod midi;
pub mod notes;
pub mod pitch;
pub mod soundcraft;
pub mod tempo;
pub mod tune;
