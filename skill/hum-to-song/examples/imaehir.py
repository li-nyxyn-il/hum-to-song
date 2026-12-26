"""Song of Imaehir: a worked example of a full arrangement. The melody is its author's own: learn from the
structure and the technique, but don't reuse the tune.

Music (melody and arrangement): (c) 2026 Casimir Quinn, CC BY-NC-ND 4.0,
https://creativecommons.org/licenses/by-nc-nd/4.0/. The programming here is MIT or Apache-2.0.

It came from a hummed verse with no chords, bar lines or steady pitch. Humcatch and phrases.py gave the
short-long lilt (6/8), 14 notes to a line, and the form A A B B A A. The style asked for was Synaulia:
reconstructed ancient Roman music, so drones, pipes, lyre and frame drum rather than chords and a kit.

It was made before Song.fading() existed, so its pipes end their notes short; don't copy those releases."""
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / 'scripts'))
from songkit import Song, key
import instruments, numpy as np

FORM = [('Prologue', 6, 86), ('I Lyra', 16, 90), ('Drums enter', 2, 92), ('II Tibia', 24, 93), ('III Syrinx', 16, 91), ('Bridge', 12, 94), ('Tympana', 4, 97), ('IV All together', 24, 98), ('Epilogue', 9, 90)]
song = Song('Song of Imaehir', FORM, meter=(6, 8), scale=('C', 'dorian')); S = song.at; add = song.add; rng = song.rng
song.ritard(S['Epilogue'] + 3, [84, 80, 75, 69, 62]); song.hall.update(decay=2.9, size=72, damping=5200); song.makeup = 3.2
out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else 'out')
if not (out / 'samples/Rhombus.wav').exists(): instruments.Kit(out / 'samples').ancient()
one = dict(play_mode=1, velocity=85)
for name, sample, root, vol, pan, send, eq, more in [
    ('Lyra', 'Lyra 62', 62, -11.5, -.12, -13, dict(hpf_on=1, hpf_freq=110, high_mid_freq=3000, high_mid_gain=4), dict(release=900, velocity=75)),
    ('Lyra high', 'Lyra 72', 72, -14, .35, -10, None, dict(release=900, velocity=75)),
    ('Lyra chords', 'Lyra 55', 55, -15, -.42, -14, dict(hpf_on=1, hpf_freq=130, low_mid_freq=300, low_mid_gain=-2.5), dict(release=700, velocity=75)),
    ('Lyra bass', 'Lyra 43', 43, -14.5, .1, -20, None, dict(release=800, velocity=70)),
    ('Tibia', 'Tibia 67', 67, -17, .1, -11, dict(hpf_on=1, hpf_freq=180, mid_freq=1450, mid_gain=-4, mid_q=1.1, high_mid_freq=3400, high_mid_gain=-1), dict(attack=22, release=90, velocity=60)),
    ('Tibia II', 'Tibia 60', 60, -19, -.3, -11, dict(hpf_on=1, hpf_freq=160, high_mid_freq=3200, high_mid_gain=-4), dict(attack=26, release=90, velocity=60)),
    ('Tibia drone', 'Drone 43', 43, -21, 0, -12, dict(hpf_on=1, hpf_freq=60, lpf_on=1, lpf_freq=2400), dict(attack=900, release=1500, velocity=60)),
    ('Syrinx', 'Syrinx 74', 74, -17.5, .28, -8, dict(hpf_on=1, hpf_freq=250, high_shelf_gain=-3), dict(attack=18, release=140, velocity=65)),
    ('Cornu', 'Cornu 55', 55, -18, -.35, -8, dict(hpf_on=1, hpf_freq=90, lpf_on=1, lpf_freq=3500), dict(attack=90, release=350, velocity=70)),
    ('Tympanum dum', 'Tympanum dum', 36, -8, 0, -19, dict(hpf_on=1, hpf_freq=42, low_mid_freq=320, low_mid_gain=-2), dict(release=600, **one)),
    ('Tympanum tek', 'Tympanum tek', 36, -8.5, .14, -15, None, dict(release=200, **one)),
    ('Sistrum', 'Sistrum', 60, -17.5, .45, -14, dict(hpf_on=1, hpf_freq=2500, high_shelf_gain=-3), dict(release=200, **one)),
    ('Crotala', 'Crotala', 60, -13.5, -.5, -13, None, dict(release=200, **one)),
    ('Cymbala', 'Cymbala', 60, -18, -.25, -9, dict(hpf_on=1, hpf_freq=700), dict(release=1500, **one)),
    ('Rhombus', 'Rhombus', 60, -17.5, 0, -10, dict(hpf_on=1, hpf_freq=55, lpf_on=1, lpf_freq=2600), dict(attack=200, release=2500, velocity=60))]:
    song.instrument(name, out / f'samples/{sample}.wav', root, vol, pan, send, 1 if name in ('Rhombus', 'Tibia drone') else .35, eq, **more)

N=dict(C=0,D=2,Eb=3,F=5,G=7,Ab=8,A=9,Bb=10); SC=[0,2,3,5,7,9,10]; below4=song.below
def line(tr,bar,L,vel,octv=0,legato=1.0,orn=0,third=False,jit=7): song.line(tr,bar,L,vel,octv,legato,orn,5 if third else None,jit)
# ---- the melody as sung: short-long feet, a pick-up and four bars to a line (start in eighths, key, length)
def tune(keys): return [(u,ky,l) for (u,l),ky in zip([(-1,1),(0,2),(2,1),(3,2),(5,1),(6,2),(8,1),(9,2),(11,1),(12,2),(14,1),(15,2),(17,1),(18,4)],keys.split())]
A=tune('C4 C4 C4 G4 G4 F4 D4 F4 D4 Eb4 Eb4 Eb4 Eb4 D4')
B=tune('C4 C4 C4 G4 G4 Bb4 G4 Bb4 D4 Eb4 Eb4 Eb4 Eb4 D4')
def vary(L,**ch):     # u<start>='key:len key:len' replaces the note that starts there
    out=[]
    for u,ky,l in L:
        r=ch.get('u%d'%u)
        if r is None: out.append((u,ky,l)); continue
        p=u
        for q in r.split(): a,b=q.split(':'); out.append((p,a,float(b))); p+=float(b)
    return out
A2=vary(A,u6='F4:1 Eb4:1',u15='Eb4:1.5 F4:.5',u18='D4:3 C4:.5 D4:1')
B2=vary(B,u3='G4:1.5 A4:.5',u6='Bb4:1.5 A4:.5',u9='Bb4:1 A4:.5 F4:.5',u18='D4:4.5')
Az=vary(A,u12='Eb4:1.5 F4:.5',u15='Eb4:1 D4:1',u17='C4:1',u18='D4:5')
VERSE=[A,A2,B,B2,A,Az]
CH={'A':[('C','G'),('Bb','F'),('Eb','Bb'),('G','D')],'B':[('C','G'),('Eb','Bb'),('C','G'),('G','D')]}
LINES='AABBAA'
def chord(b): return CH[LINES[(b//4)%6]][b%4]
def verse(tr,bar,vel,which=range(6),grow=0,**kw):
    for j,i in enumerate(which): line(tr,bar+4*j,VERSE[i],vel+grow*j,**kw)
def low(n,o=2): x=N[n]+12*(o+1); return x+12 if x<43 else x
def bass(bar0,n,vel,busy=False,grow=0):
    for b in range(n):
        r,f=chord(b); v=vel+grow*b/n; add('Lyra bass',bar0+b,0,low(r),3 if busy else 5,v+5)
        if busy: add('Lyra bass',bar0+b,3,low(f) if b%4!=3 else low(r),2.6,v-5)
        if busy and b%4==3: add('Lyra bass',bar0+b,5,46,1,v-8)
def ost(bar0,n,vel,style='roll',grow=0):
    for b in range(n):
        r,f=chord(b); a=low(r,3) if low(r,3)<=55 else low(r,3)-12; c=a+7; o=a+12; t=a+(3 if r in('C','G') else 4); t=t if t%12 in SC else c
        P={'roll':[a,c,o,c,o,c],'rock':[a,None,c,o,None,c],'sparse':[a,None,None,c,None,None],'run':[a,c,o,t+12,o,c]}[style if b%4!=3 or style=='sparse' else 'rock' if style=='roll' else 'roll']
        for i,p in enumerate(P):
            if p: add('Lyra chords',bar0+b,i,p,3,vel+grow*b/n+(9 if i==0 else 4 if i==3 else -5))
def drone(bar0,n,vel,keys=(43,)):
    for b in range(0,n,4):
        for kk in keys: add('Tibia drone',bar0+b,0,kk,6*min(4,n-b)+.4,vel,3)
# frame drum, twelve sixteenths to a bar: D full stroke, o soft full stroke, t rim, . rest, , quiet rim
PAT={'heart':['D.....o.....'],'walk':['D...t.D...t.','D...t.o.D.t.'],
     'dance':['D...t.D.t.t.','D...t,D.t...','D...t.D.t.t.','D.t.D.D.t,t,'],
     'drive':['D.t,t.D.t,t,','D.t,D.D.t,t,','D.t,t.D.t,t,','D.D.t,D,t,t,']}
def drums(bar0,n,name,vel,grow=0):
    P=PAT[name]
    for b in range(n):
        for i,c in enumerate(P[b%len(P)]):
            v=vel+grow*b/max(1,n); r=36+int(rng.integers(0,2)); u=i/2
            if c=='D': add('Tympanum dum',bar0+b,u,r,2.6,v+(11 if i==0 else 3),5)
            elif c=='o': add('Tympanum dum',bar0+b,u,r,2,v-20,5)
            elif c in 't,': add('Tympanum tek',bar0+b,u,r,.8,v-(6 if c=='t' else 26),5)
def sist(bar0,n,vel,mode='foot'):       # 'foot' follows the short-long of the words
    for b in range(n):
        for i in ({'foot':[2,5],'all':range(6),'pulse':[0,2,3,5]}[mode]): add('Sistrum',bar0+b,i,60+i%2,.8,vel+(8 if i in(2,5) else 0 if i in(0,3) else -12),6)
def crot(bar0,n,vel,grow=0):
    for b in range(n):
        for i in ([0,2,3,5] if b%2==0 else [0,2,3,4,5]): add('Crotala',bar0+b,i,60+i%2,.5,vel+grow*b/n+(8 if i in(0,3) else 0),5)
def roll(tr,bar,u,lu,per,v0,v1,key):
    m=int(round(lu*per))
    for i in range(m): add(tr,bar,u+i/per,key+(i%2),.9/per,v0+(v1-v0)*(i/m)**1.5,4)
def cym(bar,vel,u=0): add('Cymbala',bar,u,60,9,vel,0)

# ------------ Prologue: air, a drone, a lyre finding the notes
p=S['Prologue']; add('Rhombus',p,0,60,26,84,0); add('Rhombus',p+3,0,57,24,72,0); drone(p,6,62)
for bar,u,ky,v in [(0,3,'G3',58),(0,4,'D4',54),(0,5,'G4',62),(2,0,'C4',58),(2,1,'G4',62),(2,3,'F4',58),(2,5,'D4',60),(3,1,'G3',56),(3,2,'D4',58),(3,3,'Eb4',62),(3,5.2,'D4',58),(4,3,'C4',58),(4,4,'Eb4',60),(4,5,'G4',66),(5,0,'F4',60),(5,1.5,'Eb4',58),(5,3,'D4',58)]: add('Lyra',p+bar,u,ky,6,v,13)
for bar,u,ky,l,v in [(1,0,'D5',4,56),(1,4,'Eb5',.7,50),(1,4.7,'D5',2.2,52),(3,3,'G5',2.6,60),(3,5.6,'F5',.7,54),(4,.3,'D5',3.6,56)]: add('Syrinx',p+bar,u,ky,l,v,6)
cym(p,50); cym(p+3,40)
# ------------ I: the lyre alone sings four lines
v=S['I Lyra']; verse('Lyra',v,70,range(4),legato=1.7,jit=9,grow=2); bass(v,16,50); drone(v,16,52); ost(v+8,8,40,'sparse'); drums(v+8,8,'heart',46,14); cym(v+8,42)
# ------------ two bars: the drum finds the dance
l=S['Drums enter']; drums(l,2,'walk',74,8); sist(l,2,62); ost(l,2,54,'roll'); cym(l,60); roll('Sistrum',l+1,3,2.5,4,34,80,60)
# ------------ II: tibia, the whole verse
v=S['II Tibia']; verse('Tibia',v,82,legato=.9,orn=.6,grow=1); ost(v,24,52,'roll',4); bass(v,24,60); drone(v,24,58)
drums(v,8,'walk',72); drums(v+8,15,'dance',74,8); drums(v+23,1,'walk',74); sist(v,8,58); sist(v+8,16,62,'pulse')
for b in (0,8,16): cym(v+b,64)
for i in range(5):       # the lyre answers in the gap at the end of each line
    for u,ky in zip([19,20,21,22],[['D4','F4','G4','F4'],['G4','F4','Eb4','D4'],['G4','A4','Bb4','G4'],['Bb4','A4','G4','F4'],['D4','F4','G4','F4']][i]): add('Lyra',v+4*i,u,ky,2.2,58+(u==19)*6)
roll('Tympanum tek',v+23,3,3,4,46,92,36)
# ------------ III: everything falls away; panpipes, and a slow return
v=S['III Syrinx']; verse('Syrinx',v,76,range(4),octv=1,legato=.95); ost(v,8,46,'sparse'); ost(v+8,8,48,'rock',8); bass(v,16,50); drone(v,16,52)
for i in (2,3): line('Lyra',v+4*i,VERSE[i],58+3*i,legato=1.5)
drums(v+8,4,'heart',60,8); drums(v+12,4,'walk',66,8); sist(v+12,4,54); cym(v,66); cym(v+8,46); roll('Sistrum',v+15,0,5.5,4,26,74,60)
# ------------ Bridge: tibia calls, syrinx answers, and it climbs
v=S['Bridge']
def ph(tr,bar,s,vel,leg=.93,h=None):
    u=0
    for q in s.split():
        ky,l=q.split(':'); l=float(l); add(tr,bar,u,ky,l*leg,vel+(6 if u%3==0 else -3),5)
        if h: add(h,bar,u,below4(ky),l*leg,vel-10,6)
        u+=l
ph('Tibia',v,'Bb4:2 C5:1 D5:2 C5:1 Bb4:1.5 A4:.5 F4:1 G4:3',86); ph('Syrinx',v+2,'D5:2 Eb5:1 D5:2 C5:1 Bb4:1.5 C5:.5 A4:1 G4:3',84)
ph('Tibia',v+4,'C5:2 D5:1 Eb5:2 D5:1 C5:1.5 Bb4:.5 A4:1 C5:3',90); ph('Syrinx',v+6,'F5:2 Eb5:1 D5:2 Eb5:1 C5:1.5 D5:.5 Bb4:1 G4:3',88)
ph('Tibia',v+8,'G4:2 A4:1 Bb4:2 C5:1 Bb4:2 C5:1 D5:2 Eb5:1',94,h='Tibia II'); ph('Tibia',v+10,'D5:11.6',102,1,h='Tibia II'); ph('Syrinx',v+8,'G5:2 A5:1 Bb5:2 C6:1 Bb5:2 C6:1 D6:2 Eb6:1',74)
for i in range(44): add('Syrinx',v+10,i*.25,'D5' if i%2==0 else 'Eb5',.24,54+i*.8,2)
ROOT=[43,43,46,43,48,48,46,43,43,46,43,43]
for b,r in enumerate(ROOT):
    add('Lyra bass',v+b,0,r,3,64+2*b); add('Lyra bass',v+b,3,r+(7 if (r+7)%12 in SC and b<8 else 0),2.6,58+2*b)
    a=r+12
    for i,q in enumerate([0,7,12,7,12,7]): add('Lyra chords',v+b,i,a+q if (a+q)%12 in SC else a+12,2.5,50+2.2*b+(8 if i in(0,3) else 0))
for bar,ky,l in [(4,'C3',12),(6,'Bb2',6),(7,'G3',6),(8,'G3',6),(9,'Bb3',6),(10,'G3',11.5)]: add('Cornu',v+bar,0,ky,l,70+3*(bar-4),4)
drone(v,12,64,(43,50)); drums(v,4,'walk',74); drums(v+4,4,'dance',80,6); drums(v+8,2,'drive',86,6); sist(v,8,60,'pulse'); sist(v+8,2,68,'all'); cym(v,66); cym(v+4,68); cym(v+8,76)
for u in range(0,12): add('Tympanum dum',v+10,u,36+u%2,1,78+3*u+(6 if u%3==0 else 0),4)
roll('Tympanum tek',v+10,0,6,2,60,82,36); roll('Tympanum tek',v+11,0,5.5,4,76,112,36); roll('Sistrum',v+10,0,11.5,4,30,104,60); add('Rhombus',v+9,0,65,16,96,0)
# ------------ Tympana: one great stroke, then the drums alone
v=S['Tympana']; cym(v,104); drums(v,3,'drive',92,6); 
for i,c in enumerate('D.D.D.DtDtDt'): 
    if c!='.': add('Tympanum dum' if c=='D' else 'Tympanum tek',v+3,i/2,36+i%2,1.2,92+i*2 if c=='D' else 84+i*2,4)
crot(v,3,74,10); sist(v+2,1,70,'all'); roll('Sistrum',v+3,0,5.5,4,50,104,60); roll('Tympanum tek',v+3,3,2.5,4,70,108,36)
# ------------ IV: everyone
v=S['IV All together']; verse('Tibia',v,94,legato=.9,orn=.7,grow=1); verse('Syrinx',v,72,octv=1,legato=.93,grow=2); verse('Tibia II',v+8,82,range(2,6),legato=.9,third=True,grow=1)
verse('Lyra',v,74,legato=1.4); ost(v,24,62,'run',6); bass(v,24,72,True,6); drone(v,24,64); drums(v,8,'dance',88,4); drums(v+8,15,'drive',88,10); sist(v,24,66,'all'); crot(v,23,62,12)
for b in range(0,24,2): cym(v+b,98 if b%8==0 else 72)
for b in range(4,24):
    r,f=chord(b); add('Cornu',v+b,0,low(r,2)+(12 if low(r,2)<46 else 0),5.4,66+b*.8,5)
for i in range(6):
    for j,ky in enumerate([['D5','F5','G5','F5'],['G5','F5','Eb5','D5'],['G5','A5','Bb5','G5'],['Bb5','A5','G5','F5'],['D5','F5','G5','F5'],[]][i]): add('Lyra high',v+4*i,19+j,ky,2.2,70+2*i)
roll('Tympanum tek',v+7,3,2.5,4,60,104,36); roll('Tympanum tek',v+15,3,2.5,4,60,104,36)
for u in range(6): add('Tympanum dum',v+23,u,36+u%2,1,88+5*u,3)
roll('Sistrum',v+22,0,11.5,4,46,106,60); roll('Tympanum tek',v+23,0,5.5,4,66,112,36)
# ------------ Epilogue: a last stroke, and the lyre is left alone with the first line
v=S['Epilogue']; add('Tympanum dum',v,0,36,5,122,0); cym(v,108); add('Lyra bass',v,0,43,12,84,0); drone(v,8,62); add('Tibia',v,0,'D4',3.5,84,0)
line('Lyra',v+2,A[:-1],62,legato=2.2,jit=14); add('Lyra',v+5,0,'D4',12,62,0)
add('Lyra bass',v+2,0,48,6,46); add('Lyra bass',v+4,0,48,6,44); add('Lyra bass',v+5,0,43,12,46)
for u,ky,l in [(2,'D5',3),(5,'Eb5',.8),(5.8,'D5',5)]: add('Syrinx',v+5,u,ky,l,54,6)
add('Lyra chords',v+7,0,'G3',12,48,0); add('Lyra',v+7,.25,'D4',12,50,0); add('Lyra',v+7,.5,'G4',12,54,0); cym(v+7,40,.5); add('Rhombus',v+3,0,56,22,64,0)
song.render(out)
