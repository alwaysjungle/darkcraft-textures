# L73: Plumbing commit blocks the builders' pull

Area: Orchestration

## Problem
The orchestrator committed two R_CA157 proof jpgs through git plumbing straight from the shared tree, where they
sat as untracked files. The next builder's `git pull` aborted ("untracked working tree files would be overwritten"),
and B9-16 ended its run without committing. Deleting the copies by hand then raced a builder's pull.

## Lesson
A plumbing commit avoids touching the shared index, but any file it adds that also exists in the shared tree turns
into a pull conflict for whoever pulls next.

## Fix
Orchestrator plumbing commits carry only orchestration docs (NOTES, CHUNKS, COST_LOG, lessons, GPT_QUEUE, prompts,
plans). Proof images and code stay with the builder that made them; if a builder stops before committing, the next
builder in the locked span commits them (by message from the orchestrator).
