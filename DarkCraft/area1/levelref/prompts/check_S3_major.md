# Check level reference images: slice S3, shots S3-05 S3-11 S3-14 S3-21 S3-23 S3-24 S3-27 S3-29 S3-34 S3-36 S3-40 (the major wave)

The level counts as finished when the built level looks just like these images, so each image must show what the plan puts at that spot. You judge whether each image matches. Where one doesn't, you write the corrected scene text.

**Read:**
- `/home/user/darkcraft-textures/DarkCraft/area1/slices/S3.md`, sheets 1-15 (skip sheet 16);
- `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md` (the user's enemy figures);
- `/home/user/darkcraft-textures/DarkCraft/area1/levelref/shots_S3.json` (each shot's `prompt` and `covers`).

**View** the contact sheets `/home/user/darkcraft-textures/DarkCraft/area1/levelref/S3/sheet_*.jpg`. Each tile is labelled with its shot id. When a tile is too small to judge, open `levelref/S3/<id>.jpg`.

**Judge each listed shot, MATCH or MISMATCH.** A shot is a MISMATCH only when the image would mislead a level artist about that spot. That means:
- a feature the plan puts there is missing or wrong (a structure, a hazard and its tell, an enemy, an item glint, the way on);
- a feature the plan does not have is invented;
- a material or light source is wrong;
- the scale against the 1.2-tall doll is wrong by more than about half or double, or reads as a different kind of place (a pit that reads as a puddle). Smaller scale errors are artistic variation, because the plan's numbers set the exact geometry;
- an enemy does not match its CAST figure;
- the camera is not third person behind the doll;
- the image reads as a tabletop, diorama or miniature, or shows text.

Artistic variation within the plan is fine, and so is the doll's own outfit.

**Write:**
- For each MISMATCH, add a `"redo"` field to that shot in `shots_S3.json`. It holds corrected scene text (70-130 words, plain visual English, sizes against the doll, no plan ids) that names the fix plainly, for example "the doll seen from behind" or "no figure in the niche". Keep everything else in the shot as it is.
- Write `/home/user/darkcraft-textures/DarkCraft/area1/levelref/S3/check_major.json` as `[{"id": "...", "verdict": "MATCH|MISMATCH", "problem": "<one sentence, or empty>"}]`.

Budget: 40 tool calls. Reply with one line: `S3 check major: <n> MATCH, <m> MISMATCH (<ids>)`.
