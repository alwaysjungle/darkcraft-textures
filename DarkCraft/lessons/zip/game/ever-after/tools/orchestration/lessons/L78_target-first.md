# L78: Target first: the user's image comes before any work on an area

Area: Planning

## Problem
Area 1 was built for days from text specs and older references. When the user's Seedream Pro targets arrived, they
showed most of the level milky, flat and too fresh, and four GPT queue rounds were rebuilt around them. The first
mill-bridge notes were written against an image that wasn't the user's and had to be marked UNVERIFIED.

## Lesson
User (2026-10-09 ~02:15Z): "from now on this is how we get future level designs, I'll make them, before any work is
done." Every new area, room or major set piece starts with the user's target image. Nothing gets specced, briefed or
built for an area until its *_target.jpg is on the branch.

## Fix
Order for every new design:
1. Claude sends the user a shot sheet: our render if one exists (as the layout reference), a paste-ready Seedream
   prompt in the FromSoft look family, and a short must-get-right list (value, materials, detail; layout not binding).
2. The user paints it.
3. Claude commits `<name>_target.jpg` under the lock and writes its TARGET_DELTAS numbers row and [L]/[G]/[M]/[D]
   items from that jpg only.
4. GPT frames the camera (target_cameras.json), writes backlog rows, kit and area briefs and dressing packs.
5. Builders build, and prove against the target.
Items from any other image are UNVERIFIED. BUILD_QUEUE rows whose area has no target jpg stay HOLD.
