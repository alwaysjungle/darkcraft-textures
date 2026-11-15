# Drafts: motion models through one doorway

A motion model only **drafts**. GOAL keeps the rig, the solve, the laws and the honest report. The model never gets
the final say. Two rules are measured on the draft but not enforced yet: gravity in the air, and every momentum
change paid by a planted foot (see "Not done yet").

## The easy way: the Motion Draft panel (F11)

Press **F11** in the editor. Write what the body should do, set the seconds, the seed, the takes (1 to 4 seeds in a
row) and the rig, and press **Draft**. The editor keeps running while Kimodo drafts. Each take comes back with its
score on the rig (PASS or FAIL) and three buttons:

- **Play** plays it on the rig, 4 m in front of the camera.
- **Report** shows where the draft lied, where it fails on our rig, and what our laws caught.
- **Folder** opens the take's copy in `E:/Animation Tests`.

How long a take takes on the RTX 4090:

- **First draft:** about 9 s for Kimodo, because it starts the server and loads the models. Later drafts skip that.
- **Later drafts:** about 1.5 s for Kimodo, then about 0.7 s for the Crucible to judge the take. It can be played
  then.
- **Film:** the film (GIF, about 9 s) is made after any drafts still waiting, so it never holds the next take back.
  Then **Film** opens it, and it joins the take's copy on E:.

The server stops itself after `server_idle_s` (600 s) with nothing to do, which frees about 9 GB of VRAM. **free
memory** stops it at once. From GOAL, `:gif #t` films a take at once, and `:gif #f` never films it.

## The same calls from GOAL or wpctl (what the AI uses)

```lisp
(anim.draft :prompt "a person waves hello with the right hand." :seconds 3)   ; queued; returns the job name at once
(anim.draft :prompt "a person waves hello with the right hand." :seconds 3 :seed 7 :takes 3)   ; seeds 7, 8, 9
(anim.draft.status)                                       ; every job this session, and what the server is doing
(anim.draft.status :name "waves_hello_right_hand_s42")    ; one job, with its full reply once done
(anim.play :clip "crucible_draft_waves_hello_right_hand_s42" :rig "kata3_m")
(anim.draft :prompt "a person walks forward." :wait #t)    ; hold the call until done (the window stops drawing meanwhile)
(anim.draft.server :stop #t)                              ; free the server's memory now
(anim.draft.providers)
(anim.draft.list)
```

- Without `:name`, the job is named from the prompt's first words and the seed. A made name never overwrites a job
  that holds a different request; it gets `_2`, `_3` instead.
- `:rig` takes any rig; kata3_m is the default.
- Headless (`worldplanner --anim anim.draft '{...}'`) a draft runs at once, as a one-off Kimodo program with no server.

## What one call does

1. It asks the provider named in `assets/draft/providers.json` (default `kimodo`) for the motion. The provider is
   an **outside program** run in `assets/draft/jobs/<name>/`. The request (provider, model, prompt, frames, steps,
   seed) is hashed: the same request returns the cached draft without running anything.
2. It reads the draft back on the provider's own skeleton and **measures it before anything of ours touches it**.
   This is column (a) of the report, "where the draft lied":
   - **Foot slide:** the slide inside each plant. Plants are estimated from foot height and speed, with the same
     thresholds as `tools/crucible/bvh_to_track.py`.
   - **Hangs in the air:** no foot down for longer than any real jump.
   - **Floaty:** in the air, the centre of mass falls slower than 0.6 g.
   - **Unpaid momentum in the air:** the centre of mass changes its horizontal speed with no foot down.
   - **Unpaid momentum on the ground:** the feet would need more grip than a shoe on stone has (above 0.8).
   - **Teleports:** a joint moves faster than 12 m/s.

   The centre of mass comes from de Leva segment masses on the track joints.
3. It writes the draft as a Crucible track: `assets/draft/tracks/<name>.track.json`, `wp-track-1`,
   `source.kind: "draft"`. The lies become notes on their frames.
4. It runs `anim.crucible.run` on that track, on `rig` (default `kata3_m`, set by `default_rig` in providers.json; `rig: false` skips this step):
   - **Column (b):** the RAW pass and the likeness show what fitting the draft to our rig does.
   - **Column (c):** the LOCKED pass shows what our laws caught, what they did not cover, and the gaps.

Keep the three columns apart. Otherwise the draft gets blamed for our retarget, and our rig's gear gets blamed
on the draft.

## Why it is an outside program, not a linked library

- **No generative AI at bake or play time.** The Animation Kit rule is "deterministic code plus authored JSON".
  It holds because a draft enters as a file, exactly like a captured BVH reference, and is cached by its request.
  The shipped game never runs a model.
- **The models are heavy.** Kimodo's text encoder is an 8B-parameter Llama 3 (about 8 GB at q8_0) and stays out
  of the engine process.
- **Isolation.** A crash or hang in the model's C++ stops one job (`timeout_s`), not the editor. Our cargo build
  never compiles their C++23/ggml code.
- **Swapping is one JSON entry.** MotionBricks (in-betweening) comes in through the same door.

## The provider contract

A `providers.json` entry names a `kind` the engine can run (today only `kimodo-cli`) and its files. After it
runs, the program must leave these in `out/`:

- `skeleton.json`: `names`, `parents` (each parent before its child), `offsets` (parent-local, metres).
- `root_positions.f32`: frames × 3, little-endian f32, the root joint's world place.
- `local_rotations_xyzw.f32`: frames × joints × 4, the local rotations as xyzw quaternions.

Two more fields shape the request:

- **`joint_map`:** names, for each track joint (`hip.L`, `knee.L`, `ankle.L`, `ball.L`, `shoulder.L`, `elbow.L`,
  `wrist.L`, both sides, plus `neck` and `head`; optionally `tip`, `chest`), the provider's joint that stands for it.
- **`honours`:** what the provider takes. Any other request field comes back under `ignored`, and GOAL must hold
  it after the draft (for example key poses or a path).

An optional `env` map gives the program its own settings, as strings (Kimodo: `KIMODO_TEXT_LAYER_CHUNK`). When the
program fails, the reply quotes the last line of its `provider.log`.

## Kimodo (the first provider)

- **Builds:** kimodo.cpp (Apache-2.0) at `D:/AI_Anim/kimodo.cpp`, built with Visual Studio 2022 twice:
  - `build-vk/`: GGML's Vulkan backend on the RTX 4090 (needs the LunarG Vulkan SDK, installed at
    `C:/VulkanSDK/1.4.363.1`). This is provider `kimodo`, the default.
  - `build/`: CPU only. This is provider `kimodo-cpu`, the fallback (`:provider "kimodo-cpu"`).
- **Two local fixes** (`D:/AI_Anim/kimodo_tools/kimodo_cpp_local.patch`):
  - The tokenizer looped forever on a newline before punctuation (`\n//`), until "bad allocation".
  - The encoder now says how many tokens a prompt has. `KIMODO_TEXT_TRUNCATE=1` keeps the first 511, as LLM2Vec
    does; `KIMODO_TEXT_MAX_TOKENS` raises the cap.
- **Motion weights:** `D:/AI_Anim/kimodo_models/kimodo-soma-rp-v1.1-f32.gguf`, converted locally from
  `nvidia/Kimodo-SOMA-RP-v1.1`. The port's converter accepts v1.1 only. The licence is the NVIDIA Open Model
  License.
- **Text encoder:** a folder of components, `D:/AI_Anim/kimodo_models/text_q8_0`. It is Meta-Llama-3-8B-Instruct
  (the user accepted Meta's licence) merged with the two LLM2Vec adapters by the port's own numpy converter, then
  quantized to q8_0. The port's single-file packer fails on Windows ("packed tensor offsets overlap"), so the
  folder is used as is.
- **Speed, one 3 s draft (90 frames, 50 steps):**

  | build | whole run | text encoder | motion, 50 steps |
  |---|---|---|---|
  | CPU, Ryzen 5800X, 16 threads (8 threads is slower: 52 s) | 46 s | 7.2 s | about 37 s |
  | RTX 4090, text layers streamed (chunk 1) | 16 s | 10.4 s | 3.9 s |
  | RTX 4090, text model kept in VRAM (chunk 32) | 9 s, of which loading is most | 0.34 s | 1.0 s |

  In the running engine the server loads once (about 9 GB of VRAM while it runs), so a warm draft's Kimodo part is
  about 1.5 s. The Crucible's judging (two bakes, the sheet, the film) comes on top.
- **Long prompts:** the encoder reads at most 511 tokens; a longer prompt is refused and the reply says how many it
  has. Attention grows with the square of the token count and the port allocates a whole chunk of layers at once, so
  a prompt past the cap (`KIMODO_TEXT_MAX_TOKENS`) also wants `KIMODO_TEXT_LAYER_CHUNK=1`: one layer at a time, the
  same maths, a few GB.
- **What the text does:** the encoder averages every token into one 4096-value vector. Numbers, frame windows and
  bone names in a prompt do not steer the motion one by one; only the overall meaning of the words does.
- **It cannot take key poses or a path.** The port's README: "general constraint input" is not implemented,
  although NVIDIA's model supports it. So it drafts from text alone, and GOAL holds keys and paths afterwards.

## Where the files go

- **Job:** `assets/draft/jobs/<name>/` holds the prompt, the request, `provider.log` and the raw motion (`out/`).
- **Track:** `assets/draft/tracks/<name>.track.json`.
- **Crucible:** `scripts/out/anim/crucible_draft_<name>.<rig>/` holds the sheet and the film. The clip is
  `crucible_draft_<name>`.
- **Server log:** `assets/draft/server.log`, where the Kimodo server writes its own output.
- **Archive:** every finished job in the running engine is copied to providers.json `archive`, under
  `E:/Animation Tests/<day> engine drafts/<name>/`. The copy holds the prompt, the raw motion, the track, the sheet,
  the film, the reply and a REPORT.txt. The day is in UTC.

## Not done yet

- **No gravity or momentum law in the Crucible.** Its laws correct poses and never simulate a falling body. A
  flight that falls slower than gravity, or a body that changes speed with no foot down, is reported as a lie in
  column (a) and then plays as drafted. Five jump takes (seeds 7, 8, 21, 22, 42) on 2026-11-14: three fell at
  10-11 m/s2, one at 5.6 (floaty), and one never got both feet off the floor.
- **Play places the figure from the camera:** 4 m ahead, at standing height below the camera, not on the ground
  under it.
- **No F01 Clapperman rig in the kit yet.** It needs the helm (16 kg) and mace (8.5 kg) as masses. Column (c)
  with that gear is where "ordinary human where we wanted heavy and committed" shows. Until then, column (c) runs
  on `kata3_m`.
- **The MotionBricks provider** (ONNX, in `D:/AI_Anim/MotionBricks_ONNX`).
