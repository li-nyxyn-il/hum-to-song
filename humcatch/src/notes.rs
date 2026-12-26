//! Turning a wavering pitch line into held notes.
use crate::pitch::{FPS, Frame};

/// A note as it was sung: seconds, and a pitch that may lie between two keys.
#[derive(Clone, Copy, Debug)]
pub struct Sung {
    pub start: f32,
    pub end: f32,
    pub pitch: f32,
    pub db: f32,
    /// The voice went on from the note before with only a small shift in pitch. If both turn out
    /// to be on one key, they are one note.
    pub shifted: bool,
}

/// Shorter sounds than this are slides and breaths.
const MIN_FRAMES: usize = 8;
/// People often start a phrase a semitone or so off and take this long to settle on the note.
const APPROACH_FRAMES: usize = 20;
const APPROACH_SEMITONES: f32 = 1.6;
/// A sweep from one note to another passes over the keys between without stopping on them: a span
/// up to this long whose middle half moves further than this.
const SWEEP_FRAMES: usize = 24;
const SWEEP_SEMITONES: f32 = 0.6;
/// How far the loudness must fall between two notes on one pitch ("da da").
const DIP_DB: f32 = 5.0;
/// The same when small steps are wanted: enough to tell softly joined syllables apart.
const SOFT_DIP_DB: f32 = 3.5;
/// A small shift inside a held note is meant when it is held this long; anything shorter is wobble.
const SHIFT_FRAMES: usize = 25;
const RELEASE_FRAMES: usize = 45;
const SHIFT_SEMITONES: f32 = 0.25;
/// How far apart two notes must be sung to count as a small step, and how far the second may be
/// from the key it is moved to.
const STEP_SEMITONES: f32 = 0.3;
const STEP_REACH: f32 = 0.75;
/// What starting a new note costs, in semitones x frames. High enough for vibrato and slides,
/// low enough for a quick semitone step.
const NEW_NOTE: f32 = 6.0;

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Splits one unbroken stretch into spans of steady pitch: the best piecewise-constant fit.
fn steady_spans(p: &[f32], new_note: f32, per_semitone: f32) -> Vec<(usize, usize)> {
    let low = p.iter().copied().fold(f32::MAX, f32::min);
    let high = p.iter().copied().fold(f32::MIN, f32::max);
    let levels = ((high - low) * per_semitone) as usize + 2;
    let mut cost = vec![0.0f32; levels];
    // For each frame and level, whether a new note starts there, and the level it came from.
    let mut fresh = vec![false; p.len() * levels];
    let mut best_before = vec![0usize; p.len()];
    for (i, x) in p.iter().enumerate() {
        let (from, least) = cost.iter().copied().enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        best_before[i] = from;
        for (k, c) in cost.iter_mut().enumerate() {
            if i > 0 && least + new_note < *c {
                *c = least + new_note;
                fresh[i * levels + k] = true;
            }
            *c += (x - (low + k as f32 / per_semitone)).abs().min(1.5);
        }
    }
    let mut k = (0..levels).min_by(|a, b| cost[*a].total_cmp(&cost[*b])).unwrap_or(0);
    let (mut spans, mut end) = (Vec::new(), p.len());
    for i in (0..p.len()).rev() {
        if i == 0 || fresh[i * levels + k] {
            spans.push((i, end));
            end = i;
            k = best_before[i];
        }
    }
    spans.reverse();
    spans
}

/// Splits a held note where the voice settles a little higher or lower, ignoring vibrato.
fn shifts(p: &[f32]) -> Vec<(usize, usize)> {
    if p.len() < 2 * SHIFT_FRAMES {
        return vec![(0, p.len())];
    }
    // Averaging over a full turn of vibrato leaves only where the voice is centred.
    let smooth: Vec<f32> = (0..p.len())
        .map(|i| {
            let near = &p[i.saturating_sub(9)..(i + 10).min(p.len())];
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (a, b) in steady_spans(&smooth, 3.0, 10.0) {
        let centre = |(a, b): (usize, usize)| median(p[a..b].to_vec());
        match out.last_mut() {
            Some(last) if b - a < SHIFT_FRAMES || last.1 - last.0 < SHIFT_FRAMES || (centre(*last) - centre((a, b))).abs() < SHIFT_SEMITONES => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    // Letting go of a note often bends it.
    if let [.., held, (a, b)] = out.as_mut_slice()
        && *b - *a < RELEASE_FRAMES
    {
        held.1 = *b;
        out.pop();
    }
    out
}

/// Where the loudness dips and comes back inside `db`: the places one pitch was sung again.
fn dips(db: &[f32], least: f32) -> Vec<usize> {
    let mut cuts = Vec::new();
    let mut from = 0;
    let (mut peak, mut low, mut low_at) = (f32::MIN, f32::MAX, 0);
    for (i, d) in db.iter().enumerate() {
        if *d < low {
            (low, low_at) = (*d, i);
        }
        if *d > peak && peak - low < least {
            (peak, low, low_at) = (*d, *d, i);
        }
        if peak - low >= least && d - low >= least {
            if low_at - from >= MIN_FRAMES && db.len() - low_at >= MIN_FRAMES {
                cuts.push(low_at);
                from = low_at;
            }
            (peak, low, low_at) = (*d, *d, i);
        }
    }
    cuts
}

/// Firm dips, and the softer ones that leave a note's length on either side.
fn soft_dips(db: &[f32], firm: &[usize]) -> Vec<usize> {
    let mut cuts = firm.to_vec();
    for at in dips(db, SOFT_DIP_DB) {
        if cuts.iter().chain(&[0, db.len()]).all(|c| c.abs_diff(at) >= SHIFT_FRAMES) {
            cuts.push(at);
        }
    }
    cuts.sort_unstable();
    cuts
}

/// The notes in a pitch track.
pub fn find(frames: &[Frame], small_steps: bool) -> Vec<Sung> {
    let mut out: Vec<Sung> = Vec::new();
    let mut i = 0;
    while i < frames.len() {
        if frames[i].pitch.is_none() {
            i += 1;
            continue;
        }
        let begin = i;
        let mut p = Vec::new();
        while let Some(Frame { pitch: Some(x), .. }) = frames.get(i) {
            p.push(*x);
            i += 1;
        }
        if p.len() < MIN_FRAMES {
            continue;
        }
        // Steady spans; one too short to be a note is the slide into the next (or out of the last).
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut slide = None;
        for (a, b) in steady_spans(&p, NEW_NOTE, 5.0) {
            let quarter = (b - a) / 4;
            let sweeps = b - a <= SWEEP_FRAMES && b < p.len() && (p[b - 1 - quarter] - p[a + quarter]).abs() > SWEEP_SEMITONES;
            if b - a < MIN_FRAMES || sweeps {
                slide.get_or_insert(a);
                continue;
            }
            let start = slide.take().unwrap_or(a);
            let same = spans.last().is_some_and(|(c, d)| (median(p[*c..*d].to_vec()) - median(p[a..b].to_vec())).abs() < 0.6);
            match spans.last_mut() {
                Some(last) if same => last.1 = b,
                _ => spans.push((start, b)),
            }
        }
        if let (Some(_), Some(last)) = (slide, spans.last_mut()) {
            last.1 = p.len();
        }
        // The voice finding the first note after a breath is part of that note.
        if let [(a, b), (c, d), ..] = spans[..]
            && b - a <= APPROACH_FRAMES
            && (d - c) * 2 >= (b - a) * 3
            && (median(p[a..b].to_vec()) - median(p[c..d].to_vec())).abs() < APPROACH_SEMITONES
        {
            spans.remove(0);
            spans[0].0 = a;
        }
        for (a, b) in spans {
            let db: Vec<f32> = frames[begin + a..begin + b].iter().map(|f| f.db).collect();
            let mut edges = vec![0];
            let firm = dips(&db, DIP_DB);
            edges.extend(if small_steps { soft_dips(&db, &firm) } else { firm.clone() });
            edges.push(b - a);
            for e in edges.windows(2) {
                let (s, t) = (a + e[0], a + e[1]);
                // The pitch is read past the slide-in, where the note has settled.
                let settled = s + ((t - s) * 2 / 5).min(15);
                let db = db[e[0]..e[1]].iter().copied().fold(f32::MIN, f32::max);
                for (i, (from, to)) in shifts(&p[settled..t]).into_iter().enumerate() {
                    let from = if i == 0 { s } else { settled + from };
                    let read = if i == 0 { settled } else { from };
                    let to = settled + to;
                    out.push(Sung { start: (begin + from) as f32 / FPS, end: (begin + to) as f32 / FPS, pitch: median(p[read..to].to_vec()), db, shifted: i > 0 || (e[0] > 0 && !firm.contains(&e[0])) });
                }
            }
        }
    }
    out
}

/// Takes out blips far from the tune around them: a consonant, a breath or a creak can have a
/// pitch for a moment, often octaves away.
pub fn drop_blips(notes: Vec<Sung>) -> Vec<Sung> {
    let far = |i: usize| {
        let around: Vec<f32> = notes[i.saturating_sub(4)..(i + 5).min(notes.len())].iter().map(|n| n.pitch).collect();
        around.len() > 4 && notes[i].end - notes[i].start < 0.3 && (notes[i].pitch - median(around)).abs() > 9.5
    };
    (0..notes.len()).filter(|i| !far(*i)).map(|i| notes[i]).collect()
}

/// Joins the parts of a held note that landed on one key.
pub fn join(notes: Vec<Sung>, keys: Vec<u8>) -> Vec<(Sung, u8)> {
    let mut out: Vec<(Sung, u8)> = Vec::new();
    for (note, key) in notes.into_iter().zip(keys) {
        match out.last_mut() {
            Some((last, k)) if note.shifted && *k == key && (note.start - last.end).abs() < 0.02 => last.end = note.end,
            _ => out.push((note, key)),
        }
    }
    out
}

/// Puts each note on a key. Nobody hums at exactly concert pitch and many people drift, so this
/// follows how far off the voice is, letting that change only slowly. A note that falls between
/// two keys goes to the one in the tune's scale; one clearly outside the scale stays there.
/// Returns the keys and how far off the voice was at each, in semitones.
///
/// To keep small steps, `notes` is a finer reading and `guide` the ordinary one, which settles the
/// scale and the offset, so that keeping steps never moves the tune. Then a note sung clearly
/// higher or lower than the one before isn't written as the same key again when the next key in
/// the scale is nearly as close.
pub fn to_keys(notes: &[Sung], guide: Option<&[Sung]>) -> (Vec<u8>, Vec<f32>) {
    // The seven notes of C major; the other scales, minor ones included, are shifts of it.
    const SCALE: [bool; 12] = [true, false, true, false, true, true, false, true, false, true, false, true];
    let in_scale = |key: i32, home: i32| SCALE[(key - home).rem_euclid(12) as usize];
    let best = (0..12).map(|home| (home, fit(guide.unwrap_or(notes), |key| in_scale(key, home)))).min_by(|a, b| a.1.0.total_cmp(&b.1.0));
    let Some((home, (_, mut keys, mut offsets))) = best else { return Default::default() };
    if let Some(guide) = guide {
        offsets = notes.iter().map(|n| offsets[guide.partition_point(|g| g.start <= n.start).saturating_sub(1)]).collect();
        keys = notes.iter().zip(&offsets).map(|(n, off)| nearest(n.pitch - off, |key| in_scale(key, home)).1.clamp(0, 127) as u8).collect();
        for i in 1..notes.len() {
            let (before, note) = (&notes[i - 1], &notes[i]);
            let step = note.pitch - before.pitch;
            let next = i32::from(keys[i]) + step.signum() as i32;
            if keys[i] == keys[i - 1]
                && step.abs() >= STEP_SEMITONES
                && note.start - before.end < 0.4
                && note.end - note.start >= SHIFT_FRAMES as f32 / FPS
                && in_scale(next, home)
                && (note.pitch - offsets[i] - next as f32).abs() < STEP_REACH
            {
                keys[i] = next.clamp(0, 127) as u8;
            }
        }
    }
    (keys, offsets)
}

/// The key a pitch goes to, and at what cost.
fn nearest(x: f32, in_scale: impl Fn(i32) -> bool) -> (f32, i32) {
    /// What leaving the scale costs, for a note of ordinary length.
    const OUTSIDE: f32 = 0.8;
    let below = x.floor() as i32;
    let cost = |key: i32| (x - key as f32).powi(2) * 4.0 + if in_scale(key) { 0.0 } else { OUTSIDE };
    if cost(below) <= cost(below + 1) { (cost(below), below) } else { (cost(below + 1), below + 1) }
}

/// The cheapest reading of the notes in one scale: its cost, the keys, and the offset at each note.
fn fit(notes: &[Sung], in_scale: impl Fn(i32) -> bool) -> (f32, Vec<u8>, Vec<f32>) {
    const STEP: f32 = 0.05;
    const HALF: i32 = 40; // offsets from -2 to +2 semitones
    /// How stiffly the offset holds.
    const STIFF: f32 = 30.0;
    let offset = |k: usize| (k as i32 - HALF) as f32 * STEP;
    let n = (2 * HALF + 1) as usize;
    // Starting nearer to in tune is the likelier reading; past half a semitone is another key.
    let mut cost: Vec<f32> = (0..n).map(|k| if offset(k).abs() > 0.5 { f32::MAX / 4.0 } else { offset(k).abs() * 0.6 }).collect();
    let mut from = Vec::new();
    let mut before = notes.first().map_or(0.0, |x| x.start);
    for note in notes {
        let weight = ((note.end - note.start) / 0.3).clamp(0.3, 1.5);
        let hold = STIFF / (note.start - before).clamp(0.1, 4.0);
        before = note.start;
        let (mut next, mut back) = (vec![0.0; n], vec![0; n]);
        for k in 0..n {
            let (best, j) = (0..n)
                .map(|j| (cost[j] + (offset(k) - offset(j)).powi(2) * hold, j))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, k));
            next[k] = best + nearest(note.pitch - offset(k), &in_scale).0 * weight;
            back[k] = j;
        }
        cost = next;
        from.push(back);
    }
    let mut k = (0..n).min_by(|a, b| cost[*a].total_cmp(&cost[*b])).unwrap_or(HALF as usize);
    let least = cost[k];
    let mut keys = vec![0u8; notes.len()];
    let mut offsets = vec![0.0; notes.len()];
    for i in (0..notes.len()).rev() {
        keys[i] = nearest(notes[i].pitch - offset(k), &in_scale).1.clamp(0, 127) as u8;
        offsets[i] = offset(k);
        k = from[i][k];
    }
    (least, keys, offsets)
}
