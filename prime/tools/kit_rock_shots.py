"""Writes scripts/kit_rock.wps: places every built mountain kit module on maps/kit_rock in a row
and frames a three-quarter shot of each from its size (the sizes as in src/rockkit.rs)."""
import re, sys
src = open('src/rockkit.rs', encoding='utf-8').read()
mods = re.findall(r'(?:m\(|name: )"(M[^"]+)", (?:short: )?"[^"]*", (?:size: )?\(([\d.]+), ([\d.]+), ([\d.]+)\)', src)
only = sys.argv[1:]
if only:
    mods = [m for m in mods if any(m[0].startswith(o) for o in only)]
s = ['# kit_rock: place each mountain kit module and shoot it (tools/kit_rock_shots.py)', 'player (512,0,470)^3 fly']
xs, x = [], 150.0
for name, w, h, d in mods:
    w, h, d = float(w), float(h), float(d)
    x += max(w, 12) * 0.5 + 14
    xs.append((x, w, h, d))
    s += [f'pick MOUNTAIN KIT/{name}', f'cam ({x:.0f},0,{512-24})^24 ({x:.0f},0,512)^0', 'wait 10', 'tap lmb', 'wait 20']
    x += max(w, 12) * 0.5 + 14
s.append('tap F1')
for (name, *_), (x, w, h, d) in zip(mods, xs):
    dist = max(w, h) * 1.05 + 8
    s += [f'cam ({x - dist * 0.45:.1f},0,{512 - d / 2 - dist:.1f})^{h * 0.45 + 2:.1f} ({x:.1f},0,{512 - d / 2 - 2.5:.1f})^{h * 0.42:.1f}', 'wait 100', f'shot rk_{name[:4].lower()}']
open('scripts/kit_rock.wps', 'w', newline='\n').write('\n'.join(s) + '\n')
print(len(mods), 'modules')
