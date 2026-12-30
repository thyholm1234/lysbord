# Every camera profile through LightCraft: python tools/check/profiles.py <rawtoaces-data> <built dcpeval>
# dcpeval.rs: put it in crates/raw/examples of a LightCraft checkout, cargo build --release -p lightcraft-raw --example dcpeval
import sys,subprocess,json,glob
sys.path.insert(0, str(__import__('pathlib').Path(__file__).parents[2] / 'library'))
import cameras as C, numpy as np, colour
R=C.ROOT/'data/camera'; EX=sys.argv[2]
M=colour.RGB_COLOURSPACES['ITU-R BT.2020'].matrix_RGB_to_XYZ; D65=colour.xy_to_XYZ([.3127,.329]); cat=colour.adaptation.matrix_chromatic_adaptation_VonKries(D65,C.D50,transform='Bradford')
def run(d,ssf,L,refl):
    cam=ssf.T@(L[:,None]*refl); n=ssf.T@L; o=subprocess.run([EX,d],input='\n'.join(' '.join(map(repr,map(float,r))) for r in np.r_[[n/n.max()],(cam/n.max()).T]),capture_output=True,text=True)
    if o.returncode: print(o.stderr); raise SystemExit
    a=[list(map(float,l.split())) for l in o.stdout.split('\n') if l]; xy=a[0]; xyz=cat@M@np.array(a[1:]).T
    want=C.seen(refl,ssf,L)[1]
    g=lambda x:x*(want[1].sum()/x[1].sum())            # (chart-made profiles carry their own exposure)
    return C.de(g(xyz),want), xy
lights={k:colour.SDS_ILLUMINANTS[k].copy().align(C.SHAPE).values for k in('A','D50','D65','FL2')}
idx={c['model']:c for c in json.load(open(C.OUT/'index.json'))}
def rows(t,items):
    print(t); al=[]
    for src,f in items:
        ssf=C.table(R/f'{src}_380_780_5.json',3); r=[run(str(C.OUT/f),ssf,L,C.CHART) for L in lights.values()]; al.append([e.mean() for e,_ in r]); print(f'{f:34}',*(f'{k} {e.mean():.2f}/{e.max():.1f} xy {xy[0]:.3f},{xy[1]:.3f}' for k,(e,xy) in zip(lights,r)))
    print('snit',np.mean(al,0).round(2))
rows('NYE',[(s,f'{m[0]}.dcp') for s,v in C.CAMERAS.items() for m in v if m[0] in idx])
rows('GAMLE (RawTherapee)',[(a,b+'.dcp') for a,b in [('Sony_ILCE-7M4','SONY ILCE-7M4'),('Sony_ILCE-7RM4','SONY ILCE-7RM4'),('Sony_ILCE-7SM3','SONY ILCE-7SM3'),('Sony_ILCE-9','SONY ILCE-9'),('Sony_ILCE-6400','SONY ILCE-6400'),('Canon_EOS_R5','Canon EOS R5'),('Canon_EOS_R6','Canon EOS R6'),('Canon_EOS_5D_Mark_IV','Canon EOS 5D Mark IV'),('Nikon_D850','NIKON D850'),('Nikon_Z_f','NIKON Z F'),('Fujifilm_X-T4','FUJIFILM X-T4'),('Fujifilm_X-T3','FUJIFILM X-T3')]])
