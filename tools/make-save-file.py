#!/usr/bin/env python3
"""TheWorldIsYours.save from 11 copies of one save, one for each slot 0 to 10 (read by src/addsave.rs).
make-save-file.py <slots folder> "<clock 1 x y z heading>" <out file>"""
import re, struct, sys
from pathlib import Path

slots, spot, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
if len(spot.split()) != 6 or spot.split()[1] != '1': sys.exit('the spot must be "clock 1 x y z heading"')
def fnv(b):
    h = 0xcbf29ce484222325
    for c in b: h = (h ^ c) * 0x100000001b3 & 0xffffffffffffffff
    return struct.pack('<Q', h)
long = lambda b: struct.pack('<I', len(b)) + b
dirs = sorted(slots.glob('SARC00*~*/v1'))
if len(dirs) != 11: sys.exit(f'{len(dirs)} slots, not 11')
parts = [[(d / n).read_bytes() for n in '01'] for d in dirs]
f = b'TWIYSAV1' + long(spot.encode()) + long(parts[0][0]) + long(parts[0][1]) + struct.pack('<I', len(dirs))
for d, own in zip(dirs, parts):
    f += struct.pack('<I', int(re.match(r'SARC(\d+)', d.parent.name)[1]))
    for a, b in zip(parts[0], own):
        if len(a) != len(b): sys.exit('parts of different length')
        diff = [i for i in range(len(a)) if a[i] != b[i]]
        f += struct.pack('<I', len(diff)) + b''.join(struct.pack('<IB', i, b[i]) for i in diff)
    f += fnv(own[0]) + fnv(own[1])
out.write_bytes(f + fnv(f))
print(out, out.stat().st_size)
