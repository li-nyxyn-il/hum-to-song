# Arranging a single tune into a song

## Shape

One tune can carry three or four minutes if something changes every 8 to 16 bars. A form that works:

| Section | Job | Rough loudness |
|---|---|---|
| Opening | Air, a drone or one instrument hinting at the tune | -21 |
| Verse 1 | The tune alone, plainly, so that it's learned | -19 |
| Link (2 to 4 bars) | The pulse arrives | -18 |
| Verse 2 | A new voice takes the tune over a steady groove | -16 |
| Verse 3 | Everything falls away; the tune returns high or soft, then rebuilds | -18 |
| Bridge | New material made from the tune's own intervals, climbing | -15 |
| Break (2 to 4 bars) | Drums or silence: the breath before the peak | -17 |
| Verse 4 | Everyone, with harmony and a counter-line | -14 |
| Ending | One last stroke, then the opening instrument alone, slowing | -22 |

Other styles want other forms (a pop song wants a chorus, ambient wants one long arc), but the same rules hold: one new thing at a time, contrast before the climax, and a peak at about three quarters of the way through.

Let the tempo breathe: a few BPM slower at the start, a few faster at the peak, and a ritard at the end.

## The tune

- State it plainly first. Vary it later: a passing note, a split long note, a turn (`ornament=`), another octave.
- Vary the second of two equal lines a little; exact copies sound like a loop.
- In the gap at the end of a line, let another instrument answer with three or four notes.
- Harmony: `harmony=5` gives parallel fourths (old, folk, solemn), `harmony=3` gives thirds (sweet, modern). Save it for the last verse.
- Reeds and voices need small gaps between notes (`legato` .9 to .97) and long endings to phrases (see How notes end). Plucked strings ring on (1.3 to 2).

## Underneath

- Chords or drone? Much old and folk music has no chord changes: use a drone on the home note or the fifth and open fifths that follow the tune. Otherwise choose chords that contain the tune's strong notes.
- Give the middle one steady figure per section and change the figure, not just the loudness, between sections.
- Bass and low drum share the low end. Let the drum have the attack and the bass the length.

## Drums

`pattern()` takes one string per bar. For a 6/8 dance with a low stroke D and a rim t, in sixteenths:

    heart  D.....o.....
    walk   D...t.D...t.   D...t.o.D.t.
    dance  D...t.D.t.t.   D...t,D.t...
    drive  D.t,t.D.t,t,   D.t,D.D.t,t,

Move up one step per section. Build into a new section with a `roll()` in the last bar, then a cymbal or a big stroke on the downbeat. One beat of near silence before the peak does more than any roll.

## Sounding played, not programmed

`add()` and `line()` already stray in time and loudness. Add to it: lean on strong beats, swell through a line, quiet ghost strokes, different patterns on every second or fourth bar. Set `loose=0` only for hits that must land together.

## How notes end

The Sampler's `release` is the time to reach silence, and most of the fade is over in the first fifth of it. At 150 ms a note stops like a switch, and listeners call it digital even when the sample is a real instrument. So:

- Give winds, bowed strings and voices a `release` of 400 to 700, plucked strings about 2000, drones and horns 2000 to 3000.
- Call `s.fading('Pipe', 2600, breath='Exhale')` once for each melody instrument, after all its notes are written or before; either works. Phrase endings then take a second or more to die, with a soft breath under winds and voices (leave `breath` out for strings and plucks).
- `kit.breaths()` makes the samples. Give them one track each, `play_mode=1`, volume near -25, send near -8. An Inhale just before a solo entry is worth one or two uses, not more.
- For a breathier wind, raise the noise in its own sample as well.
- `s.echo = dict(time=335, feedback=24, mix=26, lpf=2200)` puts a faint, dark echo in front of the hall. Set `time` to an eighth in milliseconds: 30000 / BPM.

Tight styles (funk, electronic, staccato strings) want the short release, so leave them alone.

## Mix

- Pan by role: melody, bass and low drum near the middle, others in pairs either side.
- One shared hall, with more send for what should feel far away (pipes, horn: -8 to -11) and less for what should feel near (bass, drum: -19 or lower).
- High-pass everything that isn't bass. Cut 3 to 4 dB near 1.5 kHz from nasal reeds.
- Starting levels: melody -12 to -17, middle -15, bass -14, drone -21, low drum -8, rim -9, rattles -17. Then follow the check.
