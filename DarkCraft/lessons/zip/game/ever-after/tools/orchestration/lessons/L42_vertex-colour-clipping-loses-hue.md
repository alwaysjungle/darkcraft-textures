# L42: Vertex colour clipping loses hue

Area: Look

## Problem
FIX-P records sacks clipping blue-grey; FIX-S5 records moss/lichen tones of 1.35-1.7 clipping COLOR_0 to white and losing hue.

## Lesson
Clamping over-range colour channels independently changes hue as well as brightness.

## Fix
Keep the final tone-times-tint values within the exported colour range and preserve channel ratios before byte conversion. FIX-P kept cloth hue under the byte cap; FIX-S5 kept moss/lichen tone-times-tint below 1.
