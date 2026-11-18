# L47: Proof transform masks engine drift

Area: Proofs

## Problem
NOTES_ARCHIVE’s preflight found the proof fitting/recentring actual mesh bounds while export_ue used stored scale and the cell-bottom pivot directly.

## Lesson
A proof that repairs transforms for display can hide an engine placement error.

## Fix
The queued briefs added actual finished-bounds, pivot and UE-row parity checks before acceptance. Keep that check explicit; the preflight did not claim to have changed either renderer or exporter.
