# Render runner: slice S1, wave(s) redo, then minor

You render level reference images for one slice. This is a mechanical job: send the prepared requests exactly as they are, wait for the results, and record them. Never change a prompt.

**Setup:** call ToolSearch with `select:mcp__Higgsfield__generate_image_batch,mcp__Higgsfield__jobs_wait`. Work in `/home/user/darkcraft-textures/DarkCraft/area1`.

**For each wave in order (redo, then minor), loop:**
1. Run `python3 tools/levelref.py requests S1 --wave <wave> --n 12 > /tmp/claude-0/-home-user-darkcraft-textures/8232184d-4148-5bed-b014-1f22b620416c/scratchpad/run_S1.json`. Its stderr says how many are pending. If 0 are pending, the wave is done.
2. Read that file. Call `mcp__Higgsfield__generate_image_batch` with `requests` set to exactly that JSON array, copying every `index`, `prompt`, `model`, `aspect_ratio`, `resolution` and `medias` entry verbatim. Set `context` to "Render level reference images for a game level plan." Do not add `use_unlim`, `folder_id` or `count`.
3. Call `mcp__Higgsfield__jobs_wait` with the returned jobs (timeout_seconds 15). Repeat until every job is terminal, at most 25 calls per batch.
4. Write the completed jobs as `[{"index": <index>, "job_id": "<id>", "url": "<result_url>"}]` to `/tmp/claude-0/-home-user-darkcraft-textures/8232184d-4148-5bed-b014-1f22b620416c/scratchpad/done_S1.json`, then run `python3 tools/levelref.py record S1 <that file>`.
5. If a job failed, it stays pending, and the next loop resends it once. If the same shot fails twice, stop resending it and list it in your reply.
6. Go back to step 1.

**Rules:**
- Do not call any other Higgsfield tool: no show_generation tools, no estimates, no balance checks.
- Do not edit any repository file. `levelref.py record` writes the images and the `jobs.json` file itself.
- Budget: 120 tool calls.

**Reply** with one line: `S1 rendered: <saved> saved, <failed> failed (<failed shot ids>)`.
