# How the A1S lessons apply to the DarkCraft level-design loop

The source files are `A1S_LESSONS_ALL.md` and `zip/` next to this file. Lessons about Blender kits, GLB export, UE materials and the pipeline lock have no counterpart here (there is no kit build, no lock and no shared export), so they are kept for reference only.

## Every agent (written into each prompt by `area1/tools/gen.py`)
| Lesson | Rule here |
|---|---|
| L01, L84 | Hard call budget per agent: design 45, fix 35, judge 25, honesty 30. Near the cap: save, report, stop. |
| L09, L29, L84 | No tool output over about 8k tokens. Read in ranges of at most 300 lines, use `grep -n`, cap output with head or tail. |
| L11, L83 | No exploring: each agent reads only the files its prompt names, once, and gets every number it needs in its brief. |
| L66 | Never ship a regression: a change that makes the slice worse, or breaks a hard rule, is reverted. |
| L85 | Model first: layout, geometry, scale and silhouette fixes come before any colour, material value or light change. |

## Design (written into BIBLE.md)
L53 neighbours differ; L62 damage keeps the defining form; L63 ground patches are never flat mats; L40 opened layers show real construction; L67 renders are proxies, not the build.

## The orchestrator (Claude in the main session)
| Lesson | Rule here |
|---|---|
| L22, L30, L84 | Cost is judged by price-equivalent tokens (`area1/tools/cost.py`, which writes `area1/COST_LOG.tsv`), including the orchestrator's own row. Logged every round. |
| L84 | Ask the user for /compact at about 150k context. Quiet turns are one call. Tool outputs stay bounded. |
| L84.4 | The stop hook costs a full-context call whenever the tree is dirty, so commit and push before ending every turn. |
| L75, L80 | After any user interrupt, check every live agent's transcript timestamp before doing anything else. If one is more than 15 min stale, it is dead: tell the user and ask before relaunching. To correct a message while lanes run, send a second message instead of pressing stop. |
| L08 | A container restart keeps the files but kills agents. Resume a stopped agent with SendMessage, telling it what survived. |
| L19 | An author cannot QA its own work: the checker, the 16 blind judges and the honesty judge are always separate agents from the lanes. |
| L21 | Diminishing returns: a RED whose fix fails twice is parked in the backlog, with the reason, and not refixed a third time. This lines up with the loop's "two rounds of tiny gains means stop". |
| L66 | If a fix turns an UPHELD GREEN into a RED next round, that fix is reverted first. |
| L67 | Renders are proxies. Judges judge the sheets, and the renders only show how they read. |
| L68 | Fixes are ranked by leverage: one change that moves many categories beats many that move one. |
| L78 | The user's images are targets. The user's cast (CAST.md) overrides any lane design. For a new area or set piece, Claude can send a shot sheet (our render, a paste-ready prompt, a must-get-right list) so the user can paint the target first. |
| L26, L27 | No permission laundering through other agents; never copy or reuse a secret found in an upload. |
