"""Writes an arrangement and builds it as a real SoundCraft session, then renders and checks it.

  from songkit import Song
  s = Song('My song', [('Intro', 4, 90), ('Verse', 16, 93)], meter=(6, 8), scale=('C', 'minor'))
  s.instrument('Lyra', 'samples/Lyra 62.wav', root=62, vol=-12, pan=-.1, send=-13)
  s.line('Lyra', s.at['Verse'], tune, vel=76)
  s.render('out')

Places are (bar, pos): bars count from 0, and pos is in eighths from the bar's start, so -1 is a
pick-up. Lengths are in eighths too. Keys are names such as Eb4 (middle C is C4) or MIDI numbers."""
import json, os, pathlib, shutil, subprocess, time, warnings
import numpy as np
from scipy.io import wavfile
from scipy.signal import lfilter
HOME = pathlib.Path(os.environ.get('HUM_TO_SONG_HOME', pathlib.Path.home() / '.hum-to-song'))
QUARTER, EIGHTH, SR = 960, 480, 48000
SCALES = dict(major=[0, 2, 4, 5, 7, 9, 11], minor=[0, 2, 3, 5, 7, 8, 10], dorian=[0, 2, 3, 5, 7, 9, 10], phrygian=[0, 1, 3, 5, 7, 8, 10], lydian=[0, 2, 4, 6, 7, 9, 11],
              mixolydian=[0, 2, 4, 5, 7, 9, 10], harmonic_minor=[0, 2, 3, 5, 7, 8, 11], major_pentatonic=[0, 2, 4, 7, 9], minor_pentatonic=[0, 3, 5, 7, 10], hijaz=[0, 1, 4, 5, 7, 8, 10])

def key(k):
    """Eb4 -> 63; numbers pass through."""
    if not isinstance(k, str): return int(k)
    n = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}[k[0].upper()]; r = k[1:]
    while r and r[0] in '#b': n += 1 if r[0] == '#' else -1; r = r[1:]
    return n + 12 * (int(r) + 1)

class SoundCraft:
    """soundcraft-cli without a window, spoken to through its own MCP server. Errors stop the script."""
    def __init__(self, root):
        cli = HOME / 'bin/soundcraft-cli'
        if not cli.exists(): raise SystemExit('Run scripts/setup.sh first.')
        self.p = subprocess.Popen([str(cli), 'mcp', '--automation-read-root', str(root), '--automation-write-root', str(root)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True); self.n = 0
        self._ask('initialize', dict(protocolVersion='2025-06-18', capabilities={}, clientInfo=dict(name='songkit', version='1')))
    def _ask(self, method, params):
        self.n += 1; self.p.stdin.write(json.dumps(dict(jsonrpc='2.0', id=self.n, method=method, params=params)) + '\n'); self.p.stdin.flush(); line = self.p.stdout.readline()
        if not line: raise SystemExit('soundcraft-cli stopped: ' + self.p.stderr.read()[-800:])
        return json.loads(line)
    def tool(self, name, **args):
        r = self._ask('tools/call', dict(name=name, arguments=args))
        if 'error' in r: raise SystemExit(f"{name}: {r['error']}")
        text = r['result']['content'][0]['text']
        if r['result'].get('isError'): raise SystemExit(f'{name} {json.dumps(args)[:300]}: {text}')
        try: return json.loads(text)
        except ValueError: return text
    def do(self, command, **params): return self.tool('execute', command=command, params=params)
    def many(self, calls):
        for i in range(0, len(calls), 900):
            bad = [r for r in self.tool('batch', calls=calls[i:i + 900]) if not r['ok']]
            if bad: raise SystemExit(f'refused: {bad[0]}')
    def close(self): self.p.stdin.close(); self.p.wait()

class Song:
    def __init__(self, title, form, meter=(4, 4), scale=('C', 'minor'), seed=11):
        """form: (section name, bars, tempo in quarter notes a minute) in order."""
        self.title, self.form, self.meter = title, form, meter; self.rng = np.random.default_rng(seed)
        self.bar = QUARTER * 4 * meter[0] // meter[1]; self.at, b = {}, 0
        for name, bars, _ in form:
            if name in self.at: raise ValueError(f'two sections are called {name}')
            self.at[name] = b; b += bars
        self.bars = b; self.scale = {(key(scale[0] + '4') + i) % 12 for i in (SCALES[scale[1]] if isinstance(scale[1], str) else scale[1])}
        self.notes, self.ins, self.tempi = {}, {}, []
        self.hall = dict(plugin='plate_reverb', mix=100, pre_delay=28, decay=2.6, size=70, damping=5500, diffusion=88, low_cut=190); self.makeup = 3.0; self.echo, self.fades = None, []

    # ---- instruments and mix
    def instrument(self, name, sample=None, root=60, vol=-14, pan=0., send=-14, width=.35, eq=None, color=None, plugin=None, **params):
        """A track. `sample` plays through the Sampler (params such as attack, release, velocity, play_mode=1 for
        one-shots, fine_tune); or give a built-in `plugin`: subtractive_synth or drum_synth."""
        self.ins[name] = dict(sample=sample, root=root, vol=vol, pan=pan, send=send, width=width, eq=eq, color=color, plugin=plugin, params=params); self.notes.setdefault(name, [])
    def fading(self, track, release=2400, breath=None, rest=.25):
        """Lets the last note of each phrase die away over `release` ms, as a player running out of air. Those notes
        move to a twin track, '<track> fading', because a fade that long on every note would smear the quick ones.
        `breath` names an instrument (the Exhale sample) to play under each ending. A phrase ends where at least
        `rest` eighths of silence follow, or where a long note is followed by its own key. Short repeated notes keep their bounce."""
        if track not in self.ins: raise KeyError(f'no instrument called {track}')
        if breath and breath not in self.ins: raise KeyError(f'no instrument called {breath}')
        self.fades.append((track, release, breath, rest))
    def ritard(self, bar, tempi):
        """Slows (or quickens) bar by bar."""
        self.tempi += [(bar + i, t) for i, t in enumerate(tempi)]

    # ---- writing notes
    def add(self, track, bar, pos, k, length, vel, loose=7):
        """One note. `loose` strays the timing by about that many milliseconds, as a player would; 0 is exact."""
        if track not in self.ins: raise KeyError(f'no instrument called {track}')
        tick = bar * self.bar + pos * EIGHTH + (self.rng.normal(0, loose) * 1.6 if loose else 0)
        self.notes[track].append((max(0, round(tick)), key(k), max(50, round(length * EIGHTH)), int(np.clip(vel + self.rng.normal(0, 3.5), 10, 127))))
    def step(self, k, steps):
        """Moves by steps of the scale."""
        k, d = key(k), 1 if steps > 0 else -1
        for _ in range(abs(steps)):
            k += d
            while k % 12 not in self.scale: k += d
        return k
    def below(self, k, semitones=5):
        """The scale note at least this far under: 5 gives fourths, 3 gives thirds."""
        k = key(k) - semitones
        while k % 12 not in self.scale: k -= 1
        return k
    def line(self, track, bar, tune, vel=80, octave=0, legato=1., ornament=0., harmony=None, loose=7, swell=9):
        """A melody of (pos, key, length). Leans on the beat and swells through the middle. `ornament` is the
        chance of a quick upper note on long ones; `harmony` puts it that many semitones below, in the scale."""
        end = max(p + l for p, _, l in tune); beat = 3 if self.meter[1] == 8 and self.meter[0] % 3 == 0 else 2; full = self.bar / EIGHTH
        for p, k, l in tune:
            k = (self.below(k, harmony) if harmony else key(k)) + 12 * octave
            v = vel + (9 if p % full == 0 else 5 if p % beat == 0 else -6) + swell * np.sin(np.pi * min(max(p, 0) / end, 1))
            if ornament and l >= 1.5 and p >= 0 and p % beat == 0 and self.rng.random() < ornament:
                self.add(track, bar, p, self.step(k, 1), .22, v - 6, 3); self.add(track, bar, p + .2, k, (l - .2) * legato, v, 3)
            else: self.add(track, bar, p, k, l * legato, v, loose)
    def pattern(self, bar, bars, rows, hits, vel=80, grow=0, loose=5):
        """Drums from strings, one per bar and repeating: rows=['D..t..', ...]. A row's characters share the bar
        equally; hits maps a character to (track, key, length, how much louder)."""
        for b in range(bars):
            row = rows[b % len(rows)]; size = self.bar / EIGHTH / len(row)
            for i, c in enumerate(row):
                if c in hits:
                    t, k, l, more = hits[c]; self.add(t, bar + b, i * size, k, l, vel + more + (7 if i == 0 else 0) + grow * b / max(1, bars), loose)
                elif c not in '. -': raise ValueError(f'{c!r} is not in hits')
    def roll(self, track, bar, pos, length, k, start, end, rate=4):
        """A crescendo of repeated strokes, `rate` to an eighth."""
        n = round(length * rate)
        for i in range(n): self.add(track, bar, pos + i / rate, key(k), .9 / rate, start + (end - start) * (i / n) ** 1.5, 4)

    # ---- building
    def _finish(self):
        # The Sampler lets go of a key at the first note-off, so a note that still sounds when its key comes
        # again would cut the new one short, even to nothing. Shorten the earlier note instead.
        for notes in self.notes.values():
            notes.sort(); after = {}
            for i in range(len(notes) - 1, -1, -1):
                at, k, length, v = notes[i]
                if k in after and at + length > after[k] - 15: notes[i] = (at, k, max(10, after[k] - 15 - at), v)
                after[k] = at
        for track, release, breath, rest in self.fades:
            x, twin, keep, ends = self.ins[track], f'{track} fading', [], {}; notes = self.notes[track]
            self.instrument(twin, **{q: x[q] for q in ('sample', 'root', 'vol', 'pan', 'send', 'width', 'eq', 'color', 'plugin')}, **{**x['params'], 'release': release})
            for i, (at, k, length, v) in enumerate(notes):
                later = next((n for n in notes[i + 1:] if n[0] > at + 60), None)
                if length >= 1.45 * EIGHTH and (later is None or later[0] - at - length >= rest * EIGHTH or (later[1] == k and length >= 2.5 * EIGHTH)):
                    length = round(length * .82); self.notes[twin].append((at, k, length, v)); ends[(at + length) // EIGHTH] = (at + length - 40, v)
                else: keep.append((at, k, length, v))
            self.notes[track] = keep
            if breath: self.notes[breath] = sorted(self.notes[breath] + [(at, self.ins[breath]['root'], 900, max(20, v - 12)) for at, v in ends.values()])
        self.fades = []
    def _abrupt(self):
        out = []
        for name, x in self.ins.items():
            if x['params'].get('play_mode') or x['params'].get('release', 150) >= 300 or f'{name} fading' in self.ins: continue
            n = self.notes[name]
            if any(b[0] - a[0] - a[2] >= .25 * EIGHTH and a[2] >= EIGHTH for a, b in zip(n, n[1:])): out.append(name)
        return out
    def _build(self, out):
        out.mkdir(parents=True, exist_ok=True); samples = out / 'to load'; samples.mkdir(exist_ok=True); sc = SoundCraft(out)
        sc.do('session.new', name=self.title, sample_rate=SR, bit_depth=24); place = lambda b: f'{b + 1}|1|000'
        sc.do('event.meter', numerator=self.meter[0], denominator=self.meter[1])
        for name, _, bpm in self.form: sc.do('event.tempo', bpm=bpm, **({'at': place(self.at[name])} if self.at[name] else {}))
        for b, bpm in self.tempi: sc.do('event.tempo', bpm=bpm, at=place(b))
        for name in self.at: sc.do('markers.add', name=name, at=place(self.at[name]))
        sc.do('mix.new_bus', name='Hall'); hues = [[214, 165, 74], [178, 84, 58], [96, 150, 140], [150, 120, 70], [110, 110, 130], [120, 140, 90]]
        for i, (name, x) in enumerate(self.ins.items()):
            if x['sample'] and not pathlib.Path(x['sample']).is_file(): raise SystemExit(f"{name}: no sample at {x['sample']}")
            t = sc.do('track.new', kind='instrument', name=name, format='stereo')['tracks'][0]
            if x['sample']:
                f = samples / pathlib.Path(x['sample']).name; shutil.copy(x['sample'], f); sc.do('mix.sampler_load', track=t, path=str(f), params=dict(root_note=x['root'], **x['params']))
            else: sc.do('mix.instrument', track=t, plugin=x['plugin'] or 'subtractive_synth', params=x['params'])
            if x['eq']: sc.do('mix.insert', track=t, slot=0, plugin='eq_7band', params=x['eq'])
            sc.do('mix.volume', tracks=[t], db=x['vol']); sc.do('mix.pan', tracks=[t], pan=max(-1, x['pan'] - x['width']), index=0); sc.do('mix.pan', tracks=[t], pan=min(1, x['pan'] + x['width']), index=1)
            sc.do('mix.send', track=t, slot=0, bus='Hall', level_db=x['send']); sc.do('track.color', tracks=[t], color=x['color'] or hues[i % len(hues)])
            for sec, bars, _ in self.form:
                a, b = self.at[sec] * self.bar, (self.at[sec] + bars) * self.bar; mine = [n for n in self.notes[name] if a - 20 <= n[0] < b - 20]
                if not mine: continue
                # `end`, never `length`: SoundCraft works a length out at the opening tempo, which cuts clips short.
                c = sc.do('midi.new_clip', track=t, start=place(self.at[sec]), end=place(self.at[sec] + bars))['clip']; sc.do('clip.rename', clip=c, name=f'{name} - {sec}')
                sc.many([dict(command='midi.note_add', params=dict(clip=c, pitch=k, start_ticks=max(0, t0 - a), length_ticks=l, velocity=v)) for t0, k, l, v in mine])
        aux = sc.do('track.new', kind='aux', name='Hall reverb', format='stereo')['tracks'][0]; sc.do('track.input', tracks=[aux], input='Hall')
        h = dict(self.hall)
        if self.echo: sc.do('mix.insert', track=aux, slot=0, plugin='mod_delay', params=self.echo)
        sc.do('mix.insert', track=aux, slot=1 if self.echo else 0, plugin=h.pop('plugin'), params=h)
        m = sc.do('track.new', kind='master', name='Master', format='stereo')['tracks'][0]
        sc.do('mix.insert', track=m, slot=0, plugin='eq_7band', params=dict(hpf_on=1, hpf_freq=32, low_mid_freq=280, low_mid_gain=-1.5, high_shelf_freq=4500, high_shelf_gain=3))
        sc.do('mix.insert', track=m, slot=1, plugin='compressor', params=dict(threshold=-20, ratio=1.8, attack=30, release=220, knee=10, makeup=self.makeup, sc_hpf_on=1, sc_hpf_freq=110))
        sc.do('mix.insert', track=m, slot=2, plugin='maximizer', params=dict(threshold=0, ceiling=-1.2, release=90)); return sc
    def times(self):
        """(section, start, end) in seconds."""
        bpm, change, out, t = None, {**{self.at[n]: b for n, _, b in self.form}, **dict(self.tempi)}, [], 0.
        for name, bars, _ in self.form:
            a = t
            for b in range(self.at[name], self.at[name] + bars): bpm = change.get(b, bpm); t += self.bar / QUARTER * 60 / bpm
            out.append((name, a, t))
        return out
    def render(self, folder='out', stems=True, tail=4.):
        """Builds the session and mix.wav in `folder`, and prints the check. Stems take about 7 times as long
        as the mix; pass stems=False while only the notes are changing."""
        out = pathlib.Path(folder).resolve(); session = out / self.title
        if session.exists(): shutil.rmtree(session)
        self._finish()
        sc = self._build(session); path = session / f'{self.title}.scraft'; sc.do('session.save', path=str(path), replace=True); end = int((self.times()[-1][2] + tail) * SR)
        mix = sc.do('file.bounce_mix', path=str(session / 'mix.wav'), format='wav', bit_depth='32f', start=0, end=end, dither=False); shutil.move(session / 'mix.wav', out / 'mix.wav')
        if stems:
            shutil.rmtree(out / 'stems', ignore_errors=True); sc.do('file.bounce_stems', dir=str(session / 'stems'), format='wav', bit_depth='16', start=0, end=end, dither=False); shutil.move(session / 'stems', out / 'stems')
        sc.close(); shutil.rmtree(session / 'to load')
        for x in self.ins.values():
            c = pathlib.Path(x['sample'] or '').parent / 'Sample credits.txt'
            if x['sample'] and c.is_file(): shutil.copy(c, session)
        print(f"{self.title}: {self.bars} bars, {self.times()[-1][2]:.0f} s, {mix['lufs']:.1f} LUFS, peak {mix['peak_db']:.1f} dB\nsession: {path}\nmix:     {out / 'mix.wav'}\n"); self.check(out)
    def check(self, out):
        """What ears would catch first: balance by section, silent holes, a dull or boomy tone."""
        def read(f):
            with warnings.catch_warnings(): warnings.simplefilter('ignore'); _, x = wavfile.read(f)
            return x / 32768. if x.dtype == np.int16 else x.astype(float)
        def loud(x):
            y = lfilter([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, .73248077421585], x, axis=0); return lfilter([1, -2, 1], [1, -1.99004745483398, .99007225036621], y, axis=0)
        T, mix = self.times(), read(out / 'mix.wav'); cut = lambda x: [x[int(a * SR):int(b * SR)] for _, a, b in T]; level = lambda y: -.691 + 10 * np.log10((y ** 2).mean(0).sum() + 1e-12)
        w = max(len(n) for n in list(self.ins) + ['octave from (Hz)']); cell = lambda v: '.'.rjust(8) if v < -60 else f'{v:8.1f}'
        print('Loudness by section (LUFS)'); print(' ' * w + ''.join(f'{n[:7]:>8s}' for n, _, _ in T)); print('starts at (s)'.ljust(w) + ''.join(f'{a:8.0f}' for _, a, _ in T))
        for n in self.ins:
            f = out / 'stems' / f'{self.title} - {n}.wav'
            if f.is_file(): print(n.ljust(w) + ''.join(cell(level(s)) for s in cut(loud(read(f)))))
        print('MIX'.ljust(w) + ''.join(cell(level(s)) for s in cut(loud(mix))))
        E = [20, 60, 120, 250, 500, 1000, 2000, 4000, 8000, 16000]; print('\nShare of the energy by octave (dB)'); print('octave from (Hz)'.ljust(w) + ''.join(f'{e:8d}' for e in E[:-1]))
        for (n, _, _), s in zip(T, cut(mix.mean(1))):
            X = np.abs(np.fft.rfft(s)) ** 2; f = np.fft.rfftfreq(len(s), 1 / SR); print(n[:w].ljust(w) + ''.join(f'{10 * np.log10(X[(f >= a) & (f < b)].sum() / X.sum() + 1e-9):8.1f}' for a, b in zip(E, E[1:])))
        q = int(.25 * SR); r = 10 * np.log10(np.add.reduceat((mix ** 2).mean(1), np.arange(0, len(mix) - q, q)) / q + 1e-12); hole = [i / 4 for i in range(4, len(r)) if r[i] < np.median(r) - 24 and i / 4 < T[-1][2] - 8]
        print('\nNear-silent moments:', ', '.join(f'{h:.1f} s' for h in hole) if hole else 'none'); abrupt = self._abrupt()
        if abrupt: print('Notes that may stop abruptly (raise release, or use fading):', ', '.join(abrupt))
        empty = [n for n in self.ins if not self.notes[n]]
        if empty: print('Instruments with no notes:', ', '.join(empty))
