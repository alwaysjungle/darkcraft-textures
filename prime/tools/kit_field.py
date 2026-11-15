"""Writes maps/kit_field: every mountain kit piece on one map (7 x 7 cells of 580 m), scaled
down at the real height : width ratios; cuts and benches sit on a small mass. Also writes
scripts/kit_field.wps (an overview and one view per row)."""
import os

C = 580.0
def at(i): return 300.0 + C * (i % 7), 300.0 + C * (i // 7)

# (id, [helpers], (dx, dz, turn, len, wid, h)) per cell
M = ('mass', 0, 0, 0, 560, 560, 260)
cells = [
    ('mass', [], (0, 0, 0, 520, 520, 220)),
    ('range', [], (0, 0, 0, 540, 220, 180)),
    ('horn', [], (0, 0, 0, 480, 480, 280)),
    ('dome', [], (0, 0, 0, 400, 400, 150)),
    ('halfdome', [], (0, 0, 0, 400, 400, 150)),
    ('worn', [], (0, 0, 0, 480, 480, 110)),
    ('needle', [], (0, 0, 0, 60, 60, 120)),
    ('tor', [('mass', 0, 0, 0, 300, 300, 60)], (0, 0, 0, 30, 30, 12)),
    ('strato', [], (0, 0, 0, 540, 540, 120)),
    ('cinder', [], (0, 0, 0, 530, 530, 105)),
    ('shield', [], (0, 0, 0, 540, 540, 40)),
    ('caldera', [], (0, 0, 0, 540, 540, 72)),
    ('arete', [], (0, 0, 0, 540, 220, 176)),
    ('ridge', [], (0, 0, 0, 540, 260, 111)),
    ('spur', [], (0, 0, 0, 540, 220, 180)),
    ('hogback', [], (0, 0, 0, 500, 150, 60)),
    ('cuesta', [], (0, 0, 0, 540, 330, 55)),
    ('escarp', [], (0, 0, 0, 540, 216, 54)),
    ('buttress', [('cliff', 0, -60, 0, 540, 160, 100)], (0, -20, 90, 160, 40, 90)),
    ('col', [('ridge', 0, 0, 0, 540, 260, 150)], (0, 0, 0, 300, 300, 60)),
    ('notch', [('ridge', 0, 0, 0, 540, 260, 150)], (0, 0, 90, 300, 150, 60)),
    ('cirque', [M], (120, 0, 0, 260, 260, 15)),
    ('uvalley', [M], (60, 0, 0, 460, 200, 120)),
    ('vvalley', [M], (60, 0, 0, 460, 200, 100)),
    ('hanging', [M], (60, 0, 0, 360, 140, 60)),
    ('gorge', [('plateau', 0, 0, 0, 520, 520, 80)], (0, 0, 0, 560, 40, 70)),
    ('couloir', [('horn', 0, 0, 0, 480, 480, 280)], (110, 0, 0, 200, 20, 10)),
    ('step', [], (0, 0, 0, 60, 300, 30)),
    ('cliff', [], (0, 0, 0, 540, 160, 100)),
    ('ledges', [('mass', 0, 0, 0, 520, 520, 200)], (120, 0, 0, 300, 300, 6)),
    ('talus', [('cliff', 0, -40, 0, 540, 160, 100)], (0, 10, 90, 240, 240, 60)),
    ('fan', [], (-200, 0, 0, 540, 540, 30)),
    ('moraine', [], (0, 0, 0, 540, 80, 30)),
    ('endmoraine', [], (-100, 0, 0, 400, 100, 30)),
    ('landslide', [M], (130, 0, 0, 300, 200, 25)),
    ('rockglacier', [], (0, 0, 0, 400, 200, 25)),
    ('plateau', [], (0, 0, 0, 520, 520, 120)),
    ('mesa', [], (0, 0, 0, 400, 400, 100)),
    ('butte', [], (0, 0, 0, 150, 150, 120)),
    ('terraces', [M], (120, 0, 0, 300, 200, 12)),
    ('lake', [], (0, 0, 0, 300, 240, 15)),
    ('glacier', [M, ('uvalley', 60, 0, 0, 460, 200, 120)], (40, 0, 0, 420, 160, 25)),
    ('sinkhole', [], (0, 0, 0, 120, 120, 30)),
]
assert len(cells) == 43
root = 'D:/WorldPlanner'
d = f'{root}/maps/kit_field'
os.makedirs(d, exist_ok=True)
open(f'{d}/map.txt', 'w', newline='\n').write('name Kit field\nbiome kit\nseed 5\nsize 4096\nheight 1600\n')
lines = ['# every mountain kit piece (tools/kit_field.py)']
def put(kind, x, z, t):
    dx, dz, turn, ln, wd, h = t
    lines.append(f'{kind} {x + dx} {z + dz} {turn} {ln} {wd} {h}')
for i, (kind, helpers, t) in enumerate(cells):
    x, z = at(i)
    for hp in helpers:
        put(hp[0], x, z, hp[1:])
    put(kind, x, z, t)
open(f'{d}/landforms.txt', 'w', newline='\n').write('\n'.join(lines) + '\n')

s = ['# kit_field: views of every mountain kit piece (maps/kit_field, tools/kit_field.py)',
     'player (2048,0,300)^3 fly', 'tap F1',
     'cam (2048,3300,-1100) (2048,0,2300)', 'wait 400', 'shot kit_overview']
for r in range(7):
    z = 300 + C * r
    s += [f'cam (2048,700,{z - 1250:.0f}) (2048,40,{z:.0f})', 'wait 300', f'shot kit_row{r}']
open(f'{root}/scripts/kit_field.wps', 'w', newline='\n').write('\n'.join(s) + '\n')
print(len(lines) - 1, 'pieces')
