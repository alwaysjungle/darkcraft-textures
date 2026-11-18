# L04: Material caps brightness

Area: Look

## Problem
B9-11 wattle and B9-5b oak stayed dark; raising vertex colour (COLOR_0) to 0.9 changed nothing.

## Lesson
Final brightness = material base colour x vertex colour; a very dark material factor caps the result.

## Fix
Match neighbour brightness at the material level, not only COLOR_0; flag material/MI decisions in the backlog.
