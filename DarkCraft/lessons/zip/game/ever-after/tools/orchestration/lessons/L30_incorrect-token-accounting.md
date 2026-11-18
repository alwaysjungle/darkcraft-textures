# L30: Incorrect token accounting

Area: Cost

## Problem
TOKEN_LESSONS records final-context logging understating total usage by about 100x, and filename-based classification calling reads of “places” or “sheet” files BUILD.

## Lesson
A cost metric is only useful when both its usage totals and its activity labels are correct.

## Fix
Use token_audit.py to total the run’s per-call usage and price-weight it. Classify the operation performed, not words in a filename; check the classifier against a known run before reporting it.
