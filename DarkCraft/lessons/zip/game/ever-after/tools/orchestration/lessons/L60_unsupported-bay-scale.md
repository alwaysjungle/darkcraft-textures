# L60: Unsupported bay scale

Area: Planning

## Problem
FIX-I records a strip at scale 0.55 becoming a misfit; supported kit scaling is 0.6..1.6.

## Lesson
Dividing a host by a convenient number of bays can produce an invalid remainder even when the overall span looks right.

## Fix
Use nbays() and check every axis against the supported range before placement. Keep unsupported remainders pending a valid native/clipped solution rather than stretching them into a full bay.
