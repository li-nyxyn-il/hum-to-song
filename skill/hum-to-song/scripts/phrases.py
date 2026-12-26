#!/usr/bin/env python3
"""Shows a sung tune as lines, to find its real rhythm and form.

  phrases.py recording.m4a [another.wav ...]     hears each file, then prints its lines
  --gap 0.45      the pause in seconds that ends a line
  --bpm N         also prints where each note starts in eighths, from the line's first long note

Read the lines against each other: what repeats is the tune, what differs once is a slip."""
import argparse, json, os, pathlib, statistics as st, subprocess, tempfile
HOME = pathlib.Path(os.environ.get('HUM_TO_SONG_HOME', pathlib.Path.home() / '.hum-to-song'))

def hear(path, small_steps=False):
    with tempfile.TemporaryDirectory() as d:
        a = [str(HOME / 'bin/humcatch-cli'), 'transcribe', path, '--json'] + (['--small-steps'] if small_steps else [])
        r = subprocess.run(a, capture_output=True, text=True, env={**os.environ, 'HUMCATCH_DIR': d})
    if r.returncode: raise SystemExit(r.stderr)
    return json.loads(r.stdout)['tune']

def lines(notes, gap):
    out = []
    for n in notes:
        if not out or n['start'] - out[-1][-1]['end'] > gap: out.append([])
        out[-1].append(n)
    return out

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('files', nargs='+'); p.add_argument('--gap', type=float, default=.45); p.add_argument('--bpm', type=float); p.add_argument('--small-steps', action='store_true')
    o = p.parse_args()
    for f in o.files:
        t = hear(f, o.small_steps); L = lines(t['notes'], o.gap)
        print(f"== {os.path.basename(f)}: {len(t['notes'])} notes, {len(L)} lines, estimate {t['bpm']:.0f} BPM ({t['bpm_confidence']}), {t['likely_key']}, {t['tuning_cents']:+d} cents")
        for i, l in enumerate(L, 1):
            print(f"{i:3d}  {l[0]['start']:6.2f}s  " + ' '.join(n['name'] for n in l))
            g = [b['start'] - a['start'] for a, b in zip(l, l[1:])]
            if g: print('       gaps    ' + ' '.join(f'{x:.2f}' for x in g))
            if o.bpm:
                e = 30 / o.bpm; z = max(l[:4], key=lambda n: n['end'] - n['start'])['start']
                print('       eighths ' + ' '.join(f"{(n['start'] - z) / e:.1f}" for n in l))
        s = [b[0]['start'] - a[0]['start'] for a, b in zip(L, L[1:])]
        g = sorted(x for l in L for x in (b['start'] - a['start'] for a, b in zip(l, l[1:])))
        if s: print(f'line starts are {st.median(s):.2f} s apart (from {min(s):.2f} to {max(s):.2f})')
        if len(g) > 7:
            lo, hi = st.median(g[:len(g) // 3]), st.median(g[-len(g) // 3:])
            print(f'short gaps about {lo:.2f} s, long about {hi:.2f} s: ratio {hi / lo:.2f} (2 suggests a 6/8 lilt, 1 or 4 even beats)')
        print()
