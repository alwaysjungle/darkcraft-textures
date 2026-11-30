#!/usr/bin/env python3
"""Area 2 checker: runs Area 1's tools/check.py against this folder (slices/ and tools/layout.json).
  python3 DarkCraft/area2/tools/check.py [--slice S1] [--out FILE]
"""
import os
src = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'area1', 'tools', 'check.py')
exec(compile(open(src, encoding='utf-8').read(), src, 'exec'), {'__name__': '__main__', '__file__': os.path.abspath(__file__)})
