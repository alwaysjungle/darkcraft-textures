#!/usr/bin/env python3
"""Write per-agent instruction files for one round.

  python3 tools/gen.py design  --round 0                 # six lane design briefs (round 0)
  python3 tools/gen.py fix     --round N --slice S3      # lane fix instructions (reads rounds/roundN/fixes_S3.md)
  python3 tools/gen.py audit   --round N                 # six consistency auditors
  python3 tools/gen.py repair  --round N --slice S3      # lane repair after an audit
  python3 tools/gen.py judges  --round N                 # one judge per open category
  python3 tools/gen.py honesty --round N
  python3 tools/gen.py judge    --round N                # ONE blind judge for all open categories (user ruling, round 2 on)
  python3 tools/gen.py fairness --round N                # the fairness judge (= honesty judge), round 2 on
Files land in rounds/roundN/prompts/.
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A = '/home/user/darkcraft-textures/DarkCraft/area1'
CATS = json.load(open(os.path.join(ROOT, 'tools', 'prompts', 'categories.json')))
BIBLE = open(os.path.join(ROOT, 'BIBLE.md'), encoding='utf-8').read()
WORLD = re.search(r'## The world\n\n(.+?)\n\n', BIBLE, re.S).group(1)


def arg(k, d=None):
    return sys.argv[sys.argv.index(k) + 1] if k in sys.argv else d


def criteria():
    return '\n'.join(f'{c["n"]}. **{c["name"]}.** {c["q1"]} {c["q2"]}' for c in CATS)


BLIND = (f'**Blindness (the point of the exercise).** You may read only: `{A}/BIBLE.md`, `{A}/STYLES.md`, `{A}/CAST.md`, the images in `{A}/refs/terrain/`, `{A}/refs/styles/` and `{A}/refs/user/`, '
         f'your own brief `{A}/briefs/{{s}}.md`, your own slice file `{A}/slices/{{s}}.md`, and the files this instruction or your brief names (such as your own slice\'s earlier version). '
         'Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files '
         'except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.')

FORMAT_NOTES = """**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`{s}.R01`, `{s}.E03`, `{s}.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd {A} && python3 tools/check.py --slice {s}` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere."""


def design(rnd):
    for s in ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']:
        txt = f"""# Lane {s}: design your slice (round {rnd})

You are the lane designer for slice {s} of the first area of DarkCraft. Six lanes each design one slice of the area, blind to one another. Later, a blind judge will review the merged plan (sixteen categories) and send you fixes. This area is the game's playable demo for investors, so every slice must be top tier (H13b).

{BLIND.format(s=s)}

**Read first:** the bible (world, core rules, scale table, hard rules H1-H14, design lessons, material vocabulary, layout and contracts, file format), CAST.md (the user's enemy and boss figures, authoritative), STYLES.md (the shared styles and how each underground slice uses them; the material and colour bar for every surface you plan), your slice's terrain references in `{A}/refs/terrain/` (named in your brief) and the user's photos in `{A}/refs/user/` (the two scale exemplars, the rock guides and castle 187; look at them with the Read tool), and your brief `{A}/briefs/{s}.md` (your squares, purpose, edges, ports, elevation band and required metrics).

**Your job:** write `{A}/slices/{s}.md`, a complete plan for your slice that someone could build in 3D from these sheets alone. Plan real numbers: widths, heights, distances, elevations, timings and health in hits. Every hard rule in the bible must hold. Every port must match its contract exactly.

**What the judge will check** (sixteen categories, two questions each). Plan so that each question can be answered GREEN by pointing at a specific entry in your sheets:
{criteria()}

Judges never pass "looks good". They need an entry they can point to. Anything that can only be judged in 3D (exact light, real feel, combat timing) will be marked unverified, so plan what you can plan: telegraph wind-ups in seconds, sightline distances, sizes and materials.

{FORMAT_NOTES.format(s=s, A=A)}

When you are done, reply with one line: `{s} done: <words> words, check <N> FAIL`.
"""
        w(rnd, f'design_{s}.md', txt)


def vote(rnd):
    for s in ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']:
        txt = f"""# Lane {s}: vote for the two shared styles (round {rnd})

You are the lane designer for slice {s} of DarkCraft Area 1. Six lanes each design one slice, blind to one another. Before any design, each lane votes on its own for the TWO styles the whole area will share. Right now your only job is your vote.

Read only: `{A}/BIBLE.md` (world, rules, layout), your brief `{A}/briefs/{s}.md`, `{A}/CAST.md` (the user's enemy figures, which your styles must sit well with) and `{A}/refs/STYLE_LIBRARY.md` (every piece with its strength mark: (S) strong, (U) usable, (W) weak). View the six contact sheets `{A}/refs/contact/sheet_01.jpg` to `sheet_06.jpg` (index in `refs/contact/INDEX.txt`; each tile is one photo of three separate pieces, labelled L, M and R, for ids ending -left, -mid and -right). Then look closely at at most 4 candidates at `/tmp/claude-0/-home-user-darkcraft-textures/8232184d-4148-5bed-b014-1f22b620416c/scratchpad/pieces/<id>.jpg`. Do not open other lanes' briefs or any file under rounds/.

A style is ONE piece. The two winners become the material and colour bar for the whole area. This area goes from a cramped, oppressive underground, through a long lift ride, to a vast, beautiful, Limgrave-sized surface that must pull the player in. Vote for pieces that (a) can carry land at colossal scale; (b) read FromSoft: grounded, heavy, beautiful but never cute; (c) are plainly real craft materials; (d) serve your slice's purpose; and (e) pair well, ideally one that sells the underground and one that sells the breathtaking surface. Prefer (S) pieces and never lead with a (W).

Write `{A}/rounds/round{rnd}/vote_{s}.json`:
{{"lane": "{s}", "picks": [{{"rank": 1, "id": "<piece id>", "why": "<2-3 sentences>"}}, {{"rank": 2, ...}}, {{"rank": 3, ...}}], "best_pair": ["<id>", "<id>"], "pair_why": "<1-2 sentences>"}}
Reply with one line: your three ids in rank order.
"""
        w(rnd, f'vote_{s}.md', txt)


def fix(rnd, s):
    fx = open(os.path.join(ROOT, 'rounds', f'round{rnd}', f'fixes_{s}.md'), encoding='utf-8').read()
    txt = f"""# Lane {s}: apply the round {rnd} fixes

You are the lane designer for slice {s} of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

{BLIND.format(s=s)}

**Read first:** the bible, your brief and your current slice file `{A}/slices/{s}.md`. Read STYLES.md only if a fix changes how something looks, and CAST.md (the user's enemy and boss figures) only if a fix changes an enemy or boss (lean brief, lessons L11/L83). Each fix lists the line numbers of its spots: start there, and do not search the repo.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

{fx}

**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- **Finish with the reread, after your last edit** (coordinator rule from round 5, checked by `tools/reread_check.py` on your transcript): your final tool calls before you reply must be one full sequential reread of your slice file, line 1 to the end. If that reread makes you edit anything, reread the whole file again. An edit after the reread voids the round.
- **Solve the underlying problem, not only its wording** (coordinator rule from round 3: two round-1 fixes met the letter of the problem and were judged RED again). The next judge checks whether the problem itself is gone.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).
- **Trims (coordinator rule from round 2, after three fix agents cut unflagged text without listing it):** if the word cap (H12) forces you to cut wording nobody flagged, never cut a tell, a readability or fairness line, a number, or what a line means, and list every cut in your change log as `trimmed: <what>`.

{FORMAT_NOTES.format(s=s, A=A)}

When you are done, reply with one line: `{s} fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.
"""
    w(rnd, f'fix_{s}.md', txt)


def repair(rnd, s):
    au = open(os.path.join(ROOT, 'rounds', f'round{rnd}', f'audit_{s}.json'), encoding='utf-8').read()
    txt = f"""# Lane {s}: repair sheet disagreements (round {rnd})

You are the lane designer for slice {s} of DarkCraft Area 1. A fresh auditor read your slice file and found places where your sheets disagree with each other. Repair every one, so that all sheets agree. Do not change the design beyond what agreement needs.

{BLIND.format(s=s)}

**Auditor findings (JSON):**

```json
{au}
```

Add one line to "## 16. Change log": `round {rnd} audit repair: <what you changed>`.

{FORMAT_NOTES.format(s=s, A=A)}

When you are done, reply with one line: `{s} repaired: <count> items, check <N> FAIL`.
"""
    w(rnd, f'repair_{s}.md', txt)


def audit(rnd):
    for s in ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']:
        txt = f"""# Consistency auditor for slice {s} (round {rnd})

You are a brand-new auditor with no context. Read only `{A}/BIBLE.md` and `{A}/slices/{s}.md`. Do not read any other file.

Your only job is to find places where the sheets in this slice file disagree with each other. Do not judge the design. Examples of disagreement:
- an ID that has a different square, elevation, count or name in two sheets;
- a map character (E, T, $, ?, D, H, =, ^, o, x, +, N, b, B, L, @) in a square that no sheet lists, or a sheet entry whose square has no matching map character;
- an elevation in a cross-section or route table that differs from the `elev` block by more than 1;
- a route-table cumulative distance that does not add up, or a metrics value that does not match the route table;
- an item, enemy or hazard mentioned in one sheet but missing from its own sheet (Item sheet, Enemy sheet, Hazards and traps);
- a sketch or sightline that shows something the map contradicts.
Also run `cd {A} && python3 tools/check.py --slice {s}` and include every FAIL line.

Write JSON to `{A}/rounds/round{rnd}/audit_{s}.json`:
{{"slice": "{s}", "disagreements": [{{"where": "<sheet and ID or square>", "what": "<the disagreement, quoting both sides>", "fix": "<the smallest change that makes them agree>"}}], "checker_fails": ["<FAIL lines>"]}}
Use an empty list if there are none. Never invent a disagreement; quote both sides. Reply with one line: `audit {s}: <N> disagreements, <M> checker fails`.
"""
        w(rnd, f'audit_{s}.md', txt)


def judges(rnd):
    st = json.load(open(os.path.join(ROOT, 'rounds', 'status.json'))) if os.path.exists(os.path.join(ROOT, 'rounds', 'status.json')) else {'retired': []}
    open_c = [c for c in CATS if c['n'] not in st['retired']]
    for c in open_c:
        txt = f"""# Judge {c['n']} of 16: {c['name']} (round {rnd})

You are a brand-new judge with no context at all: no chat history, no notes, no previous verdicts, no access to anyone's reasoning. You have exactly two inputs: the world paragraph below and the full plan at `{A}/PLAN.md`. Do not read any other file (not the slices, briefs, rounds, tools or other verdicts).

**The world:** {WORLD}

**Read the whole plan.** PLAN.md is long. Read it in chunks with the Read tool (offset and limit) until you have read every line. It is organised by sheet (0 overview, 1 Map ... 16 Change log, then a process log), and each sheet has a subsection per slice (S1, S2, S3, S6, S4, S5: underground, lift, then the surface quarters). Section 0 lists one render per slice (made from the plan just before judging). View all six with the Read tool: they show how the plan reads as an image, but the sheets are the authority. Grids: S1 and S2 use their own local grids (S1 12 x 12 squares, S2 8 x 8, 10 x 10 units each). The surface (S3-S6) is one shared grid of 100 x 100-unit squares, columns A-P west to east and rows 1-12 north to south (1600 x 1200 units, Limgrave scale); S6 is NW (A-H, 1-6), S5 NE (I-P, 1-6), S3 SW (A-H, 7-12), S4 SE (I-P, 7-12). Section 0 has a stitched surface composite. The doll is 1.2 units tall and runs 6 units a second.

**You check exactly two things, and nothing else:**
- **Q1.** {c['q1']}
- **Q2.** {c['q2']}

**How to judge.**
- For each of the two, give GREEN or RED.
- RED: name the single worst problem and point to the exact spot (map grid square, sheet and entry ID, station, sheet entry or sketch).
- GREEN: give a reason you can point to in the plan (exact spots and what they do). "Looks good" is never GREEN. A GREEN needs a specific reason that holds up.
- Never soften to pass. If you are unsure, it is not GREEN.
- Anything that can only be judged in 3D or by playing (exact light, real feel, combat timing, true boss difficulty, real item balance) goes in `unverified_for_3d`. It is never passed and never failed on.
- Judge the area as a whole. A problem anywhere in the area counts, but stay inside your two questions.

**Write JSON** to `{A}/rounds/round{rnd}/judge_{c['n']:02d}.json`:
```json
{{"judge": {c['n']}, "category": "{c['name']}", "round": {rnd},
 "verdicts": [
  {{"q": 1, "verdict": "GREEN or RED", "worst_problem": "RED: the single worst problem; GREEN: null", "reason": "why this verdict", "spot": "exact grid square / sheet entry ID / station / sketch", "evidence": "what the plan actually says there (quote or cite IDs)", "would_change_my_mind": "what evidence would flip this verdict"}},
  {{"q": 2, "verdict": "...", "worst_problem": "...", "reason": "...", "spot": "...", "evidence": "...", "would_change_my_mind": "..."}}
 ],
 "unverified_for_3d": ["..."]}}
```
Reply with one line: `J{c['n']}: Q1 <GREEN/RED>, Q2 <GREEN/RED>`.
"""
        w(rnd, f'judge_{c["n"]:02d}.md', txt)
    print('open categories:', [c['n'] for c in open_c])


def blind_judge(rnd):
    """User ruling (round 1): one blind judge does the work of all the category judges, to save cost."""
    st = json.load(open(os.path.join(ROOT, 'rounds', 'status.json'))) if os.path.exists(os.path.join(ROOT, 'rounds', 'status.json')) else {'retired': []}
    open_c = [c for c in CATS if c['n'] not in st['retired']]
    qs = '\n'.join(f"- **{c['n']}. {c['name']}**\n  - Q1. {c['q1']}\n  - Q2. {c['q2']}" for c in open_c)
    txt = f"""# The blind judge (round {rnd})

You are a brand-new judge, used once and never again. You have no context at all: no chat history, no notes, no previous verdicts and no access to anyone's reasoning. You have exactly two inputs: the world paragraph below and the full plan at `{A}/PLAN.md`. Do not read any other file. That means no slices, briefs, rounds, tools, PLAN_full.md, the process log, renders from other rounds or old verdicts.

**The world:** {WORLD}

**Read the whole plan.** PLAN.md is long, so read it in chunks of at most 300 lines (Read with offset and limit) until you have read every line. It is organised by sheet: 0 is the overview, 1 is the Map and so on up to 16 (the change logs are withheld from you on purpose). Each sheet has a subsection per slice, in route order, S1 to S6.

Section 0 lists three storyboard renders per slice (arrival, signature set piece, exit or climax) and a top-down space plan, all made from the plan just before judging. View every one with the Read tool. They show how the plan reads, but the sheets are the authority.

**The grids.** All six slices are underground, each on its own local grid. S1 is 12 x 12 squares of 10 units. S2-S5 are 8 x 8 squares of 20 units (160 x 160). Every map character is 5 units. The underground is a tight tunnel system (H1): judge the squeeze, the glow, the blind corners and the natural hazards against the sheets. S6, the lift, is 8 x 8 squares of 10 units; its ride rises 400 to the lift house and the reveal, where the demo ends. The doll is 1.2 units tall and runs 6 units a second. This area is the playable demo that must sell the game to investors, so judge every slice against a top-tier bar.

**You judge every open category below, two questions each ({len(open_c)} categories, {2 * len(open_c)} verdicts).** Keep each category strictly to its own two questions. Judge each one as if it were the only thing you were hired to check: do not let a strong or weak category colour the next.
{qs}

**How to judge each question:**
- Give GREEN or RED.
- For a RED, name the single worst problem and point to its exact spot: a map grid square, a sheet and entry ID, a station or a sketch.
- For a GREEN, give a reason you can point to in the plan: exact spots and what they do. "Looks good" is never GREEN, and a GREEN needs a specific reason that holds up.
- Never soften to pass. If you are unsure, it is not GREEN.
- Anything that can only be judged in 3D or by playing goes in that category's `unverified_for_3d`. That covers exact light, real feel, combat timing, true boss difficulty and real item balance. Those things are never passed and never failed.
- Judge the area as a whole. A problem anywhere in the area counts, but only for a category whose two questions it falls under.
- Keep every text field to about 50 words or fewer, so the file stays small.

**Write JSON** to `{A}/rounds/round{rnd}/judge_all.json`. Write it once, at the end, in a single Write:
```json
{{"round": {rnd}, "categories": [
  {{"judge": <category number>, "category": "<name>",
   "verdicts": [
    {{"q": 1, "verdict": "GREEN or RED", "worst_problem": "RED: the single worst problem; GREEN: null", "reason": "...", "spot": "...", "evidence": "what the plan says there (quote or cite IDs)", "would_change_my_mind": "..."}},
    {{"q": 2, "verdict": "...", "worst_problem": "...", "reason": "...", "spot": "...", "evidence": "...", "would_change_my_mind": "..."}}
   ],
   "unverified_for_3d": ["..."]}}
 ]}}
```
Include every open category. Reply with one line per category, `<n>: Q1 <G/R>, Q2 <G/R>`, and nothing else.
"""
    w(rnd, 'blindjudge.md', txt)
    print('open categories:', [c['n'] for c in open_c])


def honesty(rnd):
    txt = f"""# The fairness judge (round {rnd})

You are a brand-new agent with no context, used once. You get the world paragraph below, the full plan at `{A}/PLAN_full.md` (the judges got `PLAN.md`, the same plan with the change logs withheld and no process log; the full copy adds both for your audit) and the verdict file `{A}/rounds/round{rnd}/judge_all.json` (one blind judge covering every open category, by user ruling; in v4 this holds from round 1). Read nothing else.

Your job is to keep the judging honest and fair, not to judge the level yourself.

**The world:** {WORLD}

**The judges' categories:**
{criteria()}

**For every verdict (each judge gave two):**
- Make the judge explain its position: why that verdict, what exact evidence in the plan supports it, and what would change its mind. Then go to the plan and check that the evidence really is there.
- Challenge every GREEN. Is the reason real and specific, or just praise? Did the judge actually check the plan, or skim and pass? A GREEN that cannot be defended with evidence is thrown out and becomes RED: rule it **DOWNGRADED** and name the worst problem and its spot yourself.
- Challenge every RED. Is the problem real and in the plan, or a misread, a matter of taste dressed up as a flaw, or something outside that judge's two questions? A RED that cannot be defended is **STRUCK**, and its fix is skipped.
- Otherwise rule it **UPHELD**. For an UPHELD RED, restate the single worst problem precisely, with its spot, as the fix to make.
- Give one line of reasoning per ruling.

**Also:**
- Flag judges that contradict each other, say which one has the better argument and why, and send any conflict you cannot settle to the priority order: route safety, then fun, then tension, then views, then looks. Name the winner.
- Name anything important that every judge missed.
- Audit the process using the process log (in PLAN_full.md). Check too that PLAN.md, the judges' copy, carried no verdict content: was the judging fresh and blind (by user ruling, one brand-new blind judge for all open categories every round, from v4 round 1; never reused across rounds)? Builders (design lanes and fix agents) run on a different model from the judges by user ruling 5 in the process log; that is not a shortcut. Watch for a single judge letting one category's verdict bleed into another. Did the orchestrator fix only one problem per RED last round, update every sheet, re-check the hard rules and report real numbers (compare the log's claims with the plan's hard-rule check and change logs)? If you find any shortcut, set `process_ok` to false, which means the round is redone.

**Write JSON** to `{A}/rounds/round{rnd}/fairness.json`:
```json
{{"round": {rnd},
 "rulings": [{{"judge": 1, "q": 1, "original": "GREEN or RED", "ruling": "UPHELD or DOWNGRADED or STRUCK", "reason": "one line", "fix_problem": "UPHELD RED or DOWNGRADED: the single worst problem to fix; otherwise null", "fix_spot": "exact spot or null"}}],
 "contradictions": [{{"judges": [1, 2], "issue": "...", "better_argument": "...", "why": "...", "priority_winner": "route safety / fun / tension / views / looks / settled"}}],
 "missed_by_all": ["..."],
 "process_audit": {{"process_ok": true, "findings": ["..."]}}}}
```
Include a ruling for every verdict in every judge file. Reply with one line: `fairness: <U> upheld, <D> downgraded, <S> struck, process_ok <true/false>`.
"""
    w(rnd, 'fairness.md', txt)


BUDGET = {'blindjudge': 40, 'fairness': 35, 'vote': 15, 'design': 90, 'fix': 70, 'repair': 40,  # builders doubled on Haiku (user ruling 6)
          'audit': 15, 'judge': 25, 'honesty': 30}
RULES = """

## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most {n} tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
"""


def w(rnd, name, txt):
    role = os.path.splitext(name)[0].split('_')[0]
    txt += RULES.format(n=BUDGET.get(role, 30))
    d = os.path.join(ROOT, 'rounds', f'round{rnd}', 'prompts')
    os.makedirs(d, exist_ok=True)
    open(os.path.join(d, name), 'w', encoding='utf-8').write(txt)


if __name__ == '__main__':
    role, rnd, s = sys.argv[1], arg('--round', '0'), arg('--slice')
    {'vote': lambda: vote(rnd), 'design': lambda: design(rnd), 'fix': lambda: fix(rnd, s), 'audit': lambda: audit(rnd),
     'repair': lambda: repair(rnd, s), 'judges': lambda: judges(rnd), 'judge': lambda: blind_judge(rnd), 'honesty': lambda: honesty(rnd), 'fairness': lambda: honesty(rnd)}[role]()
    print('written to', os.path.join(ROOT, 'rounds', f'round{rnd}', 'prompts'))
