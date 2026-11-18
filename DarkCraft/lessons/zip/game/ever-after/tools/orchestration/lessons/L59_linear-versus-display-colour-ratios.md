# L59: Linear versus display colour ratios

Area: Proofs

## Problem
FIX-U’s lock check distinguished linear light RGB, displayed light colour and rendered pixel ratios; the same sun read R/B 2.08 linear but 1.38 displayed.

## Lesson
A numerical colour target is ambiguous without its colour space and measurement location.

## Fix
Record linear RGB and display sRGB separately. Use the CA_SPLIT full/fill-only frames for pixel targets, and compare light settings only with targets specified for light settings.
