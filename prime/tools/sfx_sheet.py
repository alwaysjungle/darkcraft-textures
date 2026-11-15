"""Waveform + spectrogram contact sheet of every sfx id (first file of each, from assets/audio/sfx.json).
python tools/sfx_sheet.py [out.png]   (needs ffmpeg and Pillow; tiles via a temp dir)"""
import json, os, subprocess, sys, tempfile
from PIL import Image, ImageDraw, ImageFont
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
out = sys.argv[1] if len(sys.argv) > 1 else "sfx_sheet.png"
reg = json.load(open(os.path.join(root, "audio", "sfx.json")))
W, HW, HS, LAB, COLS = 320, 56, 96, 16, 6
tiles = []
with tempfile.TemporaryDirectory() as tmp:
    for i, (sid, d) in enumerate(sorted(reg.items(), key=lambda kv: (kv[1].get("cat", ""), kv[0]))):
        if not d.get("files"):
            continue
        src, png = os.path.join(root, d["files"][0]), os.path.join(tmp, f"{i}.png")
        lavfi = (f"[0:a]asplit[a][b];[a]showwavespic=s={W}x{HW}:colors=0xf2c14e,format=rgba[w];"
                 f"[b]showspectrumpic=s={W}x{HS}:legend=0:scale=log:color=fire,format=rgba[s];[w][s]vstack")
        r = subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", src, "-lavfi", lavfi, "-frames:v", "1", png])
        if r.returncode == 0:
            tiles.append((sid, d.get("cat", ""), d["files"][0], png))
    rows = (len(tiles) + COLS - 1) // COLS
    th = LAB + HW + HS
    sheet = Image.new("RGB", (COLS * (W + 6) + 6, rows * (th + 6) + 6), (24, 22, 30))
    dr, font = ImageDraw.Draw(sheet), ImageFont.load_default()
    for k, (sid, cat, f, png) in enumerate(tiles):
        x, y = 6 + (k % COLS) * (W + 6), 6 + (k // COLS) * (th + 6)
        im = Image.open(png).convert("RGB")
        bg = Image.new("RGB", im.size, (36, 34, 44)); bg.paste(im, (0, 0))
        sheet.paste(bg.resize((W, HW + HS)), (x, y + LAB))
        dr.text((x + 2, y + 2), f"{sid}  [{cat}]  {len(reg[sid]['files'])}f", fill=(240, 230, 210), font=font)
    sheet.save(out)
print(f"sheet {out}: {len(tiles)} ids, {COLS}x{rows}")
