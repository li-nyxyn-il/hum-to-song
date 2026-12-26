"""The Shentz sounds: throat, breath, gut, skin, bone and stone."""
# Writes the samples to ./samples. Run it in a song's folder: python3 sounds/shentz.py
import sys, pathlib; sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'skill/hum-to-song/scripts'))
import numpy as np, instruments as I
from instruments import SR, time, filt, norm, mix, vibrato, gm, membrane
k = I.Kit('samples', seed=23); r = k.rng; noise = lambda n: r.normal(size=n)
def smooth(n, hz, depth): # slow wander
    p = np.interp(np.arange(n) / SR, np.arange(int(n / SR * hz) + 3) / hz, r.normal(size=int(n / SR * hz) + 3)); return depth * p
def voice(f0, sec, formants, tilt=1.2, sub=0., growl=0., jitter=.004, breath=.02, nh=70):
    """A sung sound, harmonic by harmonic. formants: (Hz or array, width, level). `sub` adds the octave below
    that throat singers make with the false folds; `growl` shakes the loudness."""
    t = time(sec); n = len(t); f = np.broadcast_to(f0, n) * (1 + smooth(n, 7, jitter)); base = f / 2 if sub else f; ph = 2 * np.pi * np.cumsum(base) / SR; x = np.zeros(n)
    for h in range(1, nh * (2 if sub else 1)):
        fh = base * h; 
        if fh.mean() > 6500: break
        odd = sub if (sub and h % 2) else 1.; order = h / 2 if sub else h
        a = sum(g / (1 + ((fh - np.asarray(c)) / w) ** 2) for c, w, g in formants); x += odd * a * order ** -tilt * np.sin(ph * h + r.uniform(0, 6.28))
    if growl: x *= 1 + growl * np.sin(2 * np.pi * np.cumsum(27 + smooth(n, 3, 3)) / SR) * (.6 + smooth(n, 4, .3))
    return mix((1, x), (breath, filt(noise(n), 'bandpass', [400, 3000])))
s = 14; t = time(s); d2 = 73.416
sweep = 760 + 420 * (.5 - .5 * np.cos(2 * np.pi * t / 7.3)) # one overtone wanders, as in throat singing
k.save('Throat 38', voice(d2, s, [(380, 130, 1), (sweep, 45, 1.5), (2400, 260, .25)], 1.0, sub=.85, growl=.22, breath=.03), key=38)
men = [voice(110 * 2 ** (c / 1200), 8, [(430 + o, 110, 1), (780 + o, 120, .8), (2500, 300, .16)], 1.05, sub=q, growl=.12, jitter=.006, breath=.05) for c, o, q in ((-9, 0, .35), (7, 25, 0), (-3, -30, .5), (12, 40, 0), (1, 10, .2))]
k.save('Men 45', mix(*[(1, m) for m in men], (1.1, gm(52, 45, 90, 7.8, .5)[:8 * SR])), key=45)
def keen(k0, sec=3.6): # a cry that swells, trembles, and falls away
    t = time(sec); fall = -4.5 * np.clip((t - 1.7) / 1.7, 0, 1) ** 1.6; rise = -2.2 * np.exp(-t / .13); f = 440 * 2 ** ((k0 - 69 + rise + fall) / 12) * (1 + .013 * np.sin(2 * np.pi * 5.6 * t) * np.clip((t - .5) / .6, 0, 1))
    e = np.clip(t / .35, 0, 1) ** 1.4 * np.clip((sec - t) / 1.3, 0, 1) ** 1.3
    return e * mix((1, voice(f, sec, [(760, 150, 1), (1250, 170, .6), (2900, 350, .22)], 1.1, breath=.06, jitter=.007)), (.5, voice(f * 1.004, sec, [(640, 150, 1), (1100, 170, .7), (2700, 350, .2)], 1.1, breath=.05, jitter=.008)))
k.save('Keening 69', keen(69), 3.6)
def pipe(key, sec=7): # a wide, dark reed, close to breath
    a, b = gm(71, key, 88, sec, 1), gm(69, key, 84, sec, 1); n = min(len(a), len(b), int(sec * SR)); t = np.arange(n) / SR; air = filt(noise(n), 'bandpass', [500, 2600]) * (.8 + 2.5 * np.exp(-t / .07))
    return vibrato(filt(mix((.75, a[:n]), (.5, b[:n]), (.085, air)), 'lowpass', 3400, 1), 24, 4.5, .55)
k.save('Dark pipe 57', pipe(57), key=57)
def fiddle(key, sec=7): # gut strings, coarse bow
    a, b = gm(42, key, 100, sec, 1), gm(110, key, 96, sec, 1); n = min(len(a), len(b), int(sec * SR)); t = np.arange(n) / SR
    x = vibrato(mix((.8, a[:n]), (.35, b[:n])), 12, 4.9, .6); x = norm(x, 1) * (1 + .22 * np.sin(2 * np.pi * np.cumsum(31 + smooth(n, 5, 5)) / SR)); return mix((1, np.tanh(2.2 * x)), (.05, filt(noise(n), 'bandpass', [900, 4200])))
k.save('Gut fiddle 50', fiddle(50), key=50)
def bone(key, sec=6): # a breathy end-blown bone flute
    a, b = gm(77, key, 92, sec, 1), gm(75, key, 90, sec, 1); n = min(len(a), len(b), int(sec * SR)); t = np.arange(n) / SR; air = filt(noise(n), 'bandpass', [700, 5000]) * (1 + 2.5 * np.exp(-t / .08))
    return vibrato(mix((.55, a[:n]), (.6, b[:n]), (.15, air)), 20, 4.3, .5)
k.save('Bone flute 69', bone(69), key=69)
a, b = gm(58, 38, 92, 9, 1), gm(57, 38, 84, 9, 1); n = min(len(a), len(b), 9 * SR); k.save('Earth horn 38', np.tanh(1.6 * mix((.8, a[:n]), (.5, b[:n]))), key=38)
g = gm(24, 43, 100, 4, 2); h = gm(46, 43, 90, 4, 2); n = min(len(g), len(h)); k.save('Low gut 43', mix((.8, g[:n]), (.4, h[:n]), (.14, filt(noise(int(.04 * SR)), 'bandpass', [300, 1500]) * np.exp(-time(.04) / .009))) , 4, 43)
skin = [(1, 1, 1), (1.594, .5, .5), (2.136, .3, .38), (2.296, .22, .36), (2.92, .15, .25), (3.6, .08, .18)]
k.save('Great drum', mix((.95, membrane(49, .75, skin, (120, 700, .02, .35), .35, 2.6, r)), (.35, filt(gm(116, 41, 96, 2, 2), 'lowpass', 600))), 2.6)
k.save('Heart', membrane(57, .22, skin[:4], (80, 350, .02, .2), .18, .9, r), .9)
k.save('Hide', mix((1, membrane(104, .13, skin, (400, 2600, .02, .7), .12, .7, r)), (.4, membrane(171, .08, skin, (900, 3800, .012, .4), .06, .5, r))), .7)
ground = sum(np.roll(np.pad(membrane(r.uniform(58, 84), .07, skin[:3], (90, 900, .035, .9), .1, .5, r), (0, int(.2 * SR))), int(abs(r.normal(0, .014)) * SR)) for _ in range(9)); k.save('Stamp', ground, .65)
def bones(): # several dry clacks, not quite together
    x = np.zeros(int(.3 * SR))
    for _ in range(5):
        i = int(abs(r.normal(0, .012)) * SR); u = np.arange(len(x) - i) / SR; f = r.uniform(900, 1900); x[i:] += r.uniform(.4, 1) * sum(g * np.sin(2 * np.pi * f * q * u) * np.exp(-u / d) for q, g, d in ((1, 1, .012), (2.7, .6, .007), (5.2, .3, .004)))
    return x + .15 * filt(noise(len(x)), 'highpass', 2500) * np.exp(-time(.3) / .006)
k.save('Bones', bones(), .3)
t = time(.6); seeds = np.zeros(len(t))
for _ in range(120): i = int(np.clip(r.normal(.10, .06), 0, .5) * SR); u = np.arange(min(700, len(t) - i)) / SR; seeds[i:i + len(u)] += r.uniform(.2, 1) * np.sin(2 * np.pi * r.uniform(2600, 7000) * u) * np.exp(-u / .0022)
k.save('Seed rattle', seeds, .6)
t = time(2.4); f = 587.33; k.save('Stone 74', sum(g * np.sin(2 * np.pi * f * q * t) * np.exp(-t / d) for q, g, d in ((1, 1, .75), (2.76, .42, .3), (5.40, .2, .12), (8.93, .1, .06))) + .3 * filt(noise(len(t)), 'bandpass', [2500, 8000]) * np.exp(-t / .004), 2.4, 74)
t = time(12); n = len(t); wind = filt(noise(n), 'bandpass', [150, 700]) * (.6 + smooth(n, .7, .3)) + .4 * filt(noise(n), 'bandpass', [900, 1900]) * np.clip(smooth(n, .9, .5), 0, 2); grit = np.zeros(n)
for _ in range(1500): i = int(r.uniform(0, 11.8) * SR); u = np.arange(400) / SR; grit[i:i + 400] += r.exponential(.5) * np.sin(2 * np.pi * r.uniform(700, 3000) * u) * np.exp(-u / .0015)
k.save('Wind and grit', np.sin(np.pi * t / 12) ** .8 * mix((1, wind), (.35, grit)), 12)
def breath(sec, rise, low, high): # air through an open mouth, no note in it
    t = time(sec); n = len(t); e = np.clip(t / rise, 0, 1) ** 1.5 * np.exp(-np.clip(t - rise, 0, None) / (sec / 5)); x = filt(noise(n), 'bandpass', [low, high])
    return e * mix((1, x), (.6, filt(noise(n), 'bandpass', [900, 1500]))) * (1 + smooth(n, 9, .15))
k.save('Exhale', breath(1.8, .16, 350, 2600), 1.8)
k.save('Inhale', breath(.9, .55, 900, 4200), .9)
