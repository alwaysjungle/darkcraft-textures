# L35: Anchor is not wall foot

Area: Pipeline

## Problem
FIX-D placed CA042 four metres too low because wall_stack treated its top-edge wall_plane anchor as the wall foot.

## Lesson
An anchor name does not establish its height or its relationship to the finished pivot.

## Fix
Use the recorded anchor coordinates and the intended world datum; FIX-D used place_base() for CA042. Verify the finished base, top and sockets before repeating a placement row.
