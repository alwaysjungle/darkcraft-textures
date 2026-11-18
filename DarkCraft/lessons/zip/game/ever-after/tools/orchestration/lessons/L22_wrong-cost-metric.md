# L22: Wrong cost metric

Area: Cost

## Problem
Build/explore percentages made runs look bad or good regardless of what shipped.

## Lesson
Only output per dollar matters.

## Fix
Score each run by price-weighted cost per shipped variant/cell (token_audit.py -> COST_LOG.tsv); shares are diagnostic only.
