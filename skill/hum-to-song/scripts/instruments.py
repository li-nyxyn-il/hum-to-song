"""Instrument samples for SoundCraft's Sampler, from freely licensed SoundFonts and from synthesis.

SoundCraft's Sampler plays ONE sample per track across the keyboard, so sample a note in the
middle of what the part plays; more than about 8 semitones away it starts to sound unnatural.

  import instruments as ins
  kit = ins.Kit('samples')
  kit.gm('Cello', program=42, key=48, hold=6)          # any General MIDI program (0 to 127)
  kit.gm('Snare', program=0, key=38, hold=.3, drums=True)
  kit.breaths()                                         # exhale and inhale, for wind and voices
  kit.ancient()                                         # lyre, reed pipe, panpipe, horn, frame drum...
  kit.save('My blend', ins.mix((.6, a), (.4, b)))       # anything made by hand, as mono numpy at 48 kHz
"""
import pathlib, subprocess, tempfile, warnings
import mido, numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt
SR = 48000
SOUNDFONT = '/usr/share/sounds/sf2/MuseScore_General_Full.sf2'
CREDIT = '''Instrument samples made for this song.
Those that start from recorded instruments use the MuseScore_General and Fluid (R3) SoundFonts, MIT licence:
(c) 2000-2002, 2008 Frank Wen; (c) 2014-2017 Michael Cowgill; (c) 2018-2021 S. Christian Collins.
The rest are synthesised.
'''

def time(sec): return np.arange(int(sec * SR)) / SR
def filt(x, kind, freq, order=2): return sosfilt(butter(order, freq, kind, fs=SR, output='sos'), x)
def norm(x, peak=.8): return x / max(np.abs(x).max(), 1e-9) * peak
def mix(*parts):
    """Adds (level, sound) pairs, each brought to full scale first."""
    out = np.zeros(max(len(x) for _, x in parts))
    for level, x in parts: out[:len(x)] += level * norm(x, 1)
    return out
def vibrato(x, cents, hz, after):
    """Vibrato that begins `after` seconds, the way a player lets a note settle first."""
    t = np.arange(len(x)) / SR; bend = cents / 1200 * np.log(2) * np.clip((t - after) / .5, 0, 1) * np.sin(2 * np.pi * hz * t)
    return np.interp(np.clip(np.cumsum(np.exp(bend)), 0, len(x) - 1), np.arange(len(x)), x)

def gm(program, key, vel=100, hold=3., tail=3., drums=False):
    """One dry note of a General MIDI program, trimmed to its start."""
    with tempfile.TemporaryDirectory() as d:
        m = mido.MidiFile(ticks_per_beat=480); t = mido.MidiTrack(); m.tracks.append(t); ch = 9 if drums else 0
        t.append(mido.Message('program_change', channel=ch, program=program))
        t.append(mido.Message('note_on', channel=ch, note=key, velocity=vel, time=96)); t.append(mido.Message('note_off', channel=ch, note=key, time=int(hold * 960)))
        t.append(mido.MetaMessage('end_of_track', time=int(tail * 960))); m.save(f'{d}/n.mid')
        subprocess.run(['fluidsynth', '-ni', '-q', '-R', '0', '-C', '0', '-g', '0.7', '-r', str(SR), '-O', 'float', '-T', 'wav', '-F', f'{d}/n.wav', SOUNDFONT, f'{d}/n.mid'], check=True, capture_output=True)
        with warnings.catch_warnings():
            warnings.simplefilter('ignore'); _, x = wavfile.read(f'{d}/n.wav')
    x = x.astype(float).mean(1); loud = np.abs(x) > np.abs(x).max() * .004
    return x[max(0, int(np.argmax(loud)) - 24):]

def membrane(hz, decay, modes, hand, drop, sec, rng):
    """A struck round skin: `modes` are (ratio, level, decay ratio); `hand` is (low Hz, high Hz, decay, level) of the slap."""
    t = time(sec); phase = np.cumsum(hz * (1 + drop * np.exp(-t / .035))) / SR
    x = sum(g * np.sin(2 * np.pi * phase * r + rng.uniform(0, .6)) * np.exp(-t / (decay * d)) for r, g, d in modes)
    return x + filt(rng.normal(size=len(t)), 'bandpass', hand[:2]) * np.exp(-t / hand[2]) * hand[3]

class Kit:
    def __init__(self, folder='samples', seed=7):
        self.dir = pathlib.Path(folder); self.dir.mkdir(parents=True, exist_ok=True); self.rng = np.random.default_rng(seed)
        (self.dir / 'Sample credits.txt').write_text(CREDIT)

    def save(self, name, x, sec=None, key=None):
        """Writes the sample. With `key`, reports how far it is from that key in cents: fix it with fine_tune."""
        x = np.array(x[:int(sec * SR)] if sec else x, float); n = min(len(x), int(.05 * SR)); x[-n:] *= np.linspace(1, 0, n) ** 2
        wavfile.write(self.dir / f'{name}.wav', SR, (norm(x) * 32767).astype(np.int16)); note = ''
        if key is not None and len(x) > .5 * SR:
            y = x[int(.12 * SR):int(1.6 * SR)]; f0 = 440 * 2 ** ((key - 69) / 12); X = np.abs(np.fft.rfft(y * np.hanning(len(y)), 2 ** 20)); f = np.fft.rfftfreq(2 ** 20, 1 / SR); a = b = 0
            for h in range(1, 7):
                m = np.flatnonzero((f > f0 * h * .975) & (f < f0 * h * 1.025))
                if len(m): i = m[X[m].argmax()]; a += X[i] * 1200 * np.log2(f[i] / (f0 * h)); b += X[i]
            note = f'  {a / max(b, 1e-9):+.1f} cents'
        print(f'{name:22s} {len(x) / SR:5.2f} s{note}'); return name

    def gm(self, name, program, key, hold=3., drums=False, sec=None, **k):
        return self.save(name, gm(program, key, hold=hold, drums=drums, **k), sec, None if drums else key)

    def breaths(self):
        """Exhale, for the ends of phrases (see Song.fading), and Inhale, for just before one. Both have root 60."""
        def air(sec, rise, low, high):
            t = time(sec); n = len(t); noise = self.rng.normal(size=n); e = np.clip(t / rise, 0, 1) ** 1.5 * np.exp(-np.clip(t - rise, 0, None) / (sec / 5))
            return e * mix((1, filt(noise, 'bandpass', [low, high])), (.6, filt(noise, 'bandpass', [900, 1500])))
        self.save('Exhale', air(1.8, .16, 350, 2600)); self.save('Inhale', air(.9, .55, 900, 4200))

    def ancient(self):
        """Lyra, Tibia, Syrinx, Cornu, a drone, frame drum (Tympanum), Sistrum, Cymbala, Crotala, Rhombus."""
        r = self.rng; noise = lambda n: r.normal(size=n)
        def lyra(k, s):
            knock = filt(noise(int(.03 * SR)), 'bandpass', [700, 2600]) * np.exp(-time(.03) / .006); x = mix((.62, gm(46, k, 92, 4, 2)), (.5, gm(24, k, 100, 4, 2)), (.10, knock))
            self.save(f'Lyra {k}', x * np.exp(-np.arange(len(x)) / SR / (1.6 if k > 54 else 2.2)), s, k)
        for k, s in ((43, 4), (55, 3.5), (62, 3), (72, 2.6)): lyra(k, s)
        def blown(name, k, parts, s, breath, vib, drive=0):
            xs = [(g, gm(p, k, v, s, 1)) for g, p, v in parts]; n = min([int(s * SR)] + [len(x) for _, x in xs]); t = np.arange(n) / SR
            air = filt(noise(n), 'bandpass', breath[1:3]) * (.7 + 3 * np.exp(-t / .045)); x = mix(*[(g, x[:n]) for g, x in xs], (breath[0], air))
            x = vibrato(x, *vib) if vib else x; self.save(f'{name} {k}', np.tanh(drive * norm(x, 1)) if drive else x, None, k)
        blown('Tibia', 67, [(.55, 111, 96), (.6, 68, 96)], 6.5, (.022, 1500, 5200), (16, 5.1, .45), 1.5)
        blown('Tibia', 60, [(.55, 111, 96), (.6, 68, 96)], 6.5, (.022, 1500, 5200), (16, 5.1, .45), 1.5)
        blown('Syrinx', 74, [(1, 75, 100)], 5.5, (.05, 900, 4500), (13, 4.7, .35)); blown('Cornu', 55, [(.8, 60, 88), (.4, 57, 80)], 6.5, (.004, 300, 1500), None)
        d = mix((.8, gm(70, 43, 80, 14, 1)), (.25, filt(gm(109, 43, 80, 14, 1), 'lowpass', 1800)))[:13 * SR]; t = np.arange(len(d)) / SR
        self.save('Drone 43', d * (1 + .10 * np.sin(2 * np.pi * .31 * t) + .05 * np.sin(2 * np.pi * .83 * t)), None, 43)
        skin = [(1, 1, 1), (1.594, .55, .55), (2.136, .32, .42), (2.296, .25, .4), (2.653, .18, .3), (3.6, .10, .2)]; rim = [(1, .3, .5), (2.136, .6, .4), (3.6, .7, .3), (4.9, .55, .25), (6.2, .4, .2)]
        self.save('Tympanum dum', mix((.85, membrane(78, .42, skin, (250, 1500, .012, .30), .22, 1.6, r)), (.28, filt(gm(116, 48, 90, 1.5, 2), 'lowpass', 900))), 1.6)
        self.save('Tympanum tek', membrane(118, .11, rim, (1200, 6500, .016, .55), .05, .5, r))
        t = time(.45); x = np.zeros(len(t))
        for _ in range(9):
            i = int(abs(r.normal(0, .018)) * SR); u = t[:len(t) - i]
            for _ in range(5): x[i:] += r.uniform(.08, .2) * np.sin(2 * np.pi * r.uniform(3300, 9800) * u + r.uniform(0, 6)) * np.exp(-u / (.045 * r.uniform(.5, 1.3)))
        self.save('Sistrum', x + .25 * filt(noise(len(t)), 'highpass', 5000) * np.exp(-t / .03))
        t = time(3.6); x = sum(g * np.sin(2 * np.pi * b * q * t + r.uniform(0, 6)) * np.exp(-t / d) for b in (1190, 1203) for q, g, d in [(1, 1, 1.3), (2.02, .5, .9), (2.74, .6, .8), (3.76, .4, .55), (5.1, .35, .4), (6.7, .25, .28), (8.4, .18, .2)])
        self.save('Cymbala', x + 1.2 * filt(noise(len(t)), 'highpass', 4000) * np.exp(-t / .012))
        self.save('Crotala', mix((.8, gm(0, 85, 100, .3, .6, True)), (.5, membrane(620, .02, [(1, 1, 1), (2.7, .5, .6)], (1800, 6000, .004, .6), 0, .3, r))), .3)
        t = time(9); swell = np.sin(np.pi * t / 9); turn = .5 + .5 * np.sin(2 * np.pi * np.cumsum(1.15 + .55 * swell) / SR); ph = np.cumsum(62 + 26 * turn + 10 * swell) / SR
        self.save('Rhombus', swell ** 1.3 * (.25 + .75 * turn) * (.5 * sum(np.sin(2 * np.pi * ph * k) / k ** .9 for k in range(1, 9)) + 1.6 * filt(noise(len(t)), 'bandpass', [180, 1400])))
