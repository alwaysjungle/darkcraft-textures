# L34: Catalog drops new variants

Area: Pipeline

## Problem
FIX-D found that assemble silently dropped newly added variants when PARTS_CATALOG had not been rebuilt.

## Lesson
Building a mesh and registering a family do not update every downstream consumer.

## Fix
Run the registration chain in order: import Lane-B kits in memory, castle register, village register, manifest, catalog last. Check that new variant IDs reach both the catalog and the emitted placement ledger.
