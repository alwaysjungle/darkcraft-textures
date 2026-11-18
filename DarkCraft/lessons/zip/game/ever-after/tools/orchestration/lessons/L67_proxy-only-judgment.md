# L67: Proxy-only judgment

Area: Look

## Problem
Every quality call for two days was made on Blender Cycles proofs. The game had never run in Unreal
(game/unreal/test_results/ empty), and the 24 tiling materials ship base colour only (no _N, no _ORM), so in UE every
kit wall would be flat-shaded colour. The proxy hid both facts.

## Lesson
Check the real render target early and on a schedule. A proxy render can look acceptable while the shipped path is
missing whole map types.

## Fix
LOTF_PLAN.md track T1 (first UE run on the PC, screenshots committed) and track T2 (layered material with normal
and ORM maps for the six main slots, Blender and UE sides together).
