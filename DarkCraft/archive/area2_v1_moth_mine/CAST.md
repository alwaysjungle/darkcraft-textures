# The cast of Area 2 (The Gnawed Deep)

Designed for this area. Every lane reads this file. Ordinary enemies, the mini-boss, the elite, the boss and the NPCs come only from here (A2-H6). Sizes are against the 1.2-unit doll. Moves, numbers and placements live in the slice sheets (8, 9 and 10). This file holds looks, silhouettes, habits and story.

**Silhouette rule.** No two figures share an outline:
- the Filler is a hunched sack doll;
- the Crawler is a low lump;
- the moth is a flat wing-shape;
- the Warden is upright and blocky;
- the Tallyman is very tall and thin, with a hook;
- the Encased Warden is a huge cocoon on legs;
- the Mothmother is wings.

**Palette.** Copper and verdigris are allowed only on the Tallyman's lens. Cedar red-brown is allowed on the wardens, their lines and their rooms. Neither is ever used as land.

## Ordinary enemies

### A2-01 Hollowed Filler (both slices)
- **Body:** a hunched burlap miner doll, 1.3 tall (`burlap_coarse_tan`, `hessian_heavy_rough`).
  - A grey canvas work apron (`canvas_weathered_grey`).
  - One glossy button eye left, the other a torn hole (`button_plastic_glossy`).
  - Split seams leak grey fuzz (`fiberfill_polyester`).
  - A tally number is stitched on its chest (`thread_cotton_fine`).
  - Under the burlap, a fist-sized bulge crawls: the larva driving it.
- **Weapon:** a miner's pick (`balsa_wood_pale` haft, `iron_rusted` head) or a carding paddle (a pale board bristling with bent wire, `wire_baling_singed`).
- **Habit:** it moves like a puppet. Its head lolls, then snaps upright when it hears the doll. It lies among real husks and looks like one until its bulge moves (AW4).
- **Story:** the miners, still at their posts, eaten from inside.

### A2-02 Case-Crawler (both slices)
- **Body:** a moth larva, 0.8 long.
  - An ivory grub body (`wax_paraffin_clear`, tinted ivory) with a glossy black head capsule (`tar_enamel_black`).
  - It lives in a case 1.0 long that it builds from whatever it eats: chalk-white batting in S1 (`batting_polyester`), grey wool in S2 (`wool_roving_needlefelt`).
- **Habit:** it clings to walls and floors as a lump of the local stone. Only its head capsule shows, glinting. It withdraws into its case when hit from the front, and a kick turns it over (AW5).
- **Story:** the reason the mine fell; it builds its house from the world, and from dolls.

### A2-03 Dust-Moth (both slices; mostly S2)
- **Body:** an adult moth, wingspan 1.6, body 0.6, of grey-brown wool (`wool_roving_needlefelt`).
  - Wings of frayed muslin (`muslin_bleached_frayed`) dusted silver and soot-grey (`foil_aluminum_crinkled` glints, `ash_soot_charcoal`).
  - Feathered antennae of fine thread on wire (`thread_cotton_fine`, `wire_baling_singed`).
- **Habit:** it rests flat against walls with its wings spread, and in the dark it is nearly invisible. It goes to the brightest light within 20 (AW2), it never crosses cedar, and it hunts in flocks of 2-4.
- **Story:** the Mother's brood, grown; they fly up the Moth Road to the far light.

### A2-04 Cedar Warden (S2)
- **Body:** an upright doll guard, 1.7 tall, in plank armour of cedar (stained balsa and bark shavings, `balsa_wood_pale` stained red-brown, `bark_twig_dried`) over a hessian body (`hessian_heavy_rough`).
  - The helm is a turned cedar bowl with a T-slit.
  - Shavings are tucked in every joint, so it smells of cedar.
- **Weapon:** a two-handed cedar mallet, its head bound in iron hoops (`iron_rusted`), or a pick-spear.
- **Habit:** disciplined and grim, and hostile to anything that comes up from below, the doll included. It never leaves its line. It steps over its own tripwires, which is the tell that one is there. It throws cedar shavings to make ward patches. No moth or larva comes near it.
- **Story:** the last of the mine's wardens, holding a line that has already fallen behind them.

## The mini-boss (S1)

### A2-05 The Tallyman, Foreman of the Seams
- **Body:** a very tall, gaunt doll, 2.6 tall, of hessian (`hessian_heavy_rough`) darned in dozens of places in a darker thread: his wife's work (`thread_cotton_fine`).
  - The head is a canvas sack sewn shut with rows of tally stitches in fives (`canvas_weathered_grey`).
  - A single verdigris-rimmed thimble lens is set over one eye-hole (`patina_copper_verdigris`).
  - A canvas apron, and a tally board of scored pale timber strapped to his back (`balsa_wood_pale`).
  - Larval bulges crawl in his chest.
- **Weapon:** **the Unpicker**, a long pale pole ending in a forked seam-ripper hook of polished steel (`steel_needle_polished`), with a chipped red bead on its short tine (`enamel_crimson_chipped`).
- **Habit:** he counts. Every few seconds his free hand scratches a mark in the air. He tears runs in woven floors with the hook (AW1).
- **Story:** he went down for his miners and came back hollow; he still tallies every doll that falls down the chute.

## The optional elite (S2)

### A2-06 The Encased Warden
- **Body:** a Cedar Warden the larvae cased alive. A hunched walking cocoon 2.4 tall of grey felt and wool lint (`felt_pressed_grey`, `wool_roving_needlefelt`).
  - The case is studded with his own split cedar planks.
  - One arm, still in cedar, swings his mallet free of it.
  - Through a split at the top his T-slit helm still shows.
  - Two or three Case-Crawlers ride on his back.
- **Habit:** slow, terribly strong, and still guarding the Undercroft door he died at. The cedar inside him keeps his own moths off him, but not the larvae, which nest in the case.
- **Story:** the Warden who held longest; the larvae could not eat him through the cedar, so they built a house around him instead.

## The area boss (S2)

### A2-07 The Mothmother, Wearer of Eyes
- **Body:** a great moth.
  - **Size:** wingspan 14, body 5 long, 4.5 tall when she stands.
  - **Body:** thick grey-brown wool with a combed ruff of fibre at the throat (`wool_roving_needlefelt`, `fiberfill_polyester`).
  - **Antennae:** two feathered antennae, each 3 long (`thread_cotton_fine` on `wire_baling_singed`).
  - **Proboscis:** coiled under her head, wire wrapped in thread.
  - **Legs:** bundled twig and wire (`bark_twig_dried`).
- **The wings:** layered torn lace over frayed muslin (`lace_antique_torn`, `muslin_bleached_frayed`), dusted silver and soot (`foil_aluminum_crinkled`, `ash_soot_charcoal`).
  - Where a moth has eye-spots, she has rings of button eyes, hundreds of glossy black and brown buttons sewn in concentric rings (`button_plastic_glossy`): the eyes of every doll her brood has eaten.
  - In light the rings glint like a crowd looking back.
- **Abdomen:** it trails a veil of egg-silk (`cheesecloth_rotted_grey`).
- **Habit:** she drinks light. She sleeps on the brightest glow-bank in the Lamp Hall, and she goes to any bank the doll bares (AW2).
- **Story:** the mine's true queen; the end of every doll that came down the chute, and the start of every moth that flies up the road.

## Friendly NPCs

### A2-08 Mother Darn (S1)
- **Body:** a small old doll, 1.1 tall, of grey felt patched in a hundred darns (`felt_pressed_grey`, `thread_cotton_fine`).
  - Button eyes behind wire spectacles (`wire_baling_singed`).
  - A pale darning egg in her lap (`balsa_wood_pale`) and a long polished darning needle (`steel_needle_polished`).
- **Habit:** she sits facing the wall of her cedar alcove, darning moth holes, and the larvae eat them open again every night. She does not turn round when she first speaks.
- **Story:** the Tallyman's wife. She has darned every miner who came back up, and is waiting for one who has not.

### A2-09 Brother Lint (S2)
- **Body:** a thin doll of muslin worn so fine you can see through it (`muslin_bleached_frayed`).
  - Dust-Moths rest on him like a living cloak, wings slowly opening and closing.
  - His button eyes are gone; the holes are neatly hemmed.
- **Habit:** he kneels at a lace window he cut in the shape of a moth and speaks softly of the Unmaking. He gives freely. If he is attacked, the moths on him rise to fight, and he weeps.
- **Story:** a Filler who was not eaten, because he offered himself; he believes the far light is where the unmade go.
