"""Cuts picker thumbnails (assets/thumbs/<slug>.png, 192 px) from the review shots
scripts/out/rk_<code>.png of the parts named on the command line (codes), or of every part."""
import re, subprocess, os, sys
src = open('src/rockkit.rs', encoding='utf-8').read()
names = re.findall(r'(?:m\(|name: )"(M[^"]+)", (?:short: )?"', src)
want = sys.argv[1:]
def slug(n):
    s = ''
    for ch in n:
        if ch.isalnum() and ch.isascii(): s += ch.lower()
        elif s and not s.endswith('_'): s += '_'
    return s.rstrip('_')
done = 0
for n in names:
    if want and not any(n.startswith(w) for w in want): continue
    shot = f'scripts/out/rk_{n[:4].lower()}.png'
    if os.path.exists(shot):
        subprocess.run(['ffmpeg', '-y', '-loglevel', 'error', '-i', shot, '-vf', 'crop=ih:ih:(iw-ih)/2:0,scale=192:192', f'assets/thumbs/{slug(n)}.png'], check=True)
        done += 1
print(done, 'thumbs')
