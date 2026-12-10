# PWG simgesini üretir: python3 packaging/logo.py packaging/pwg.svg (numpy + matplotlib).
import numpy as np, matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt, sys

S = 256
BG, PLATE, BRASS, BRASS_DIM, TEXT, ACC = "#0d1115", "#151b21", "#c9a453", "#75612f", "#ece4d0", "#e8572a"

def contours(x0, y0, w, h, levels):
    X, Y = np.meshgrid(np.linspace(0, 1, 160), np.linspace(0, 1, 160))
    Z = (1.0*np.exp(-((X-.30)**2+(Y-.35)**2)/.05) + .8*np.exp(-((X-.78)**2+(Y-.25)**2)/.035)
         + .6*np.exp(-((X-.65)**2+(Y-.80)**2)/.06) + .15*np.sin(7*X+2*Y)*np.cos(5*Y))
    cs = plt.contour(X, Y, Z, levels=levels)
    out = []
    for segs in cs.allsegs:
        for seg in segs:
            if len(seg) < 8: continue
            pts = seg[::2]
            d = "M" + " L".join(f"{x0+px*w:.1f} {y0+py*h:.1f}" for px, py in pts)
            out.append(d)
    plt.close()
    return out

# Stepped frontline: own land lower-left, cells 16px.
C = 16
# Düzensiz piksel sınırı (oyundaki kare kenarları gibi), 12 px adım.
_h = [120, 120, 108, 120, 120, 108, 108, 96, 84, 60, 60, 84, 96, 108, 108, 120, 108, 108]
steps = []
for i, y in enumerate(_h):
    x0, x1 = 16 + i * 12.5, 16 + (i + 1) * 12.5 if i < 17 else 240
    steps += [(x0, y), (x1, y)]
def front_path():
    return "M" + " L".join(f"{x} {y}" for x, y in steps)
own = front_path() + " L240 240 L16 240 Z"

def letters(dx, dy, k):
    P = "M 20 28 H 34 C 40 28 44 32 44 38 C 44 44 40 48 34 48 H 27 V 58 H 20 Z M 27 34 V 42 H 33 C 35.5 42 37 40.5 37 38 C 37 35.5 35.5 34 33 34 Z"
    W = "M 48 28 H 55 L 58.5 47 L 61.5 36 H 66.5 L 69.5 47 L 73 28 H 80 L 73.5 58 H 66.5 L 64 49 L 61.5 58 H 54.5 Z"
    G = "M 108 28 V 34 H 92 V 52 H 101 V 47 H 96 V 41 H 108 V 58 H 91 C 87.5 58 85 55.5 85 52 V 34 C 85 30.5 87.5 28 91 28 Z"
    return f'<g transform="translate({dx} {dy}) scale({k})" fill="{TEXT}" fill-rule="evenodd"><path d="{P}"/><path d="{W}"/><path d="{G}"/></g>'

def chevron(x, y, s, fill):
    return (f'<path d="M{x} {y} l{s} {s} l-{s} {s} h{-s*0.7:.1f} l{s} {-s} l{-s} {-s} Z" fill="{fill}"/>')

def icon():
    topo = "".join(f'<path d="{d}" fill="none" stroke="{BRASS}" stroke-opacity="0.22" stroke-width="1.6"/>'
                   for d in contours(16, 16, 224, 224, 10))
    chev = "".join(f'<path d="M{144-15} {y+15} L144 {y} L{144+15} {y+15}" fill="none" stroke="{TEXT}" stroke-opacity="{o}" stroke-width="6.5" stroke-linejoin="miter"/>'
                   for y, o in [(76, 1), (98, .7), (120, .4)])
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {S} {S}">
  <defs>
    <clipPath id="plate"><rect x="16" y="16" width="224" height="224" rx="40"/></clipPath>
    <pattern id="hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <rect width="8" height="8" fill="{ACC}" fill-opacity="0.16"/>
      <rect width="3" height="8" fill="{ACC}" fill-opacity="0.30"/>
    </pattern>
    <linearGradient id="shade" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.55"/>
    </linearGradient>
  </defs>
  <rect width="{S}" height="{S}" rx="52" fill="{BG}"/>
  <g clip-path="url(#plate)">
    <rect x="16" y="16" width="224" height="224" fill="{PLATE}"/>
    {topo}
    <path d="{own}" fill="url(#hatch)"/>
    <rect x="16" y="150" width="224" height="90" fill="url(#shade)"/>
  </g>
  <g opacity="0.95">{chev}</g>
  <path d="{front_path()}" fill="none" stroke="{ACC}" stroke-width="7" stroke-linejoin="miter" stroke-linecap="butt"/>
  {letters(25.6, 134, 1.6)}
  <rect x="16" y="16" width="224" height="224" rx="40" fill="none" stroke="{BRASS}" stroke-opacity="0.6" stroke-width="2.5"/>
</svg>
'''
open(sys.argv[1], "w").write(icon())
