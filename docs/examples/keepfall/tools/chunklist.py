"""chunklist.py LIST: the chunks fracture.py printed, as a Luau table: per piece, each chunk's file,
its middle in the piece (kit units, y up) and its box."""
import re, sys, collections
ch = collections.defaultdict(list)
for line in open(sys.argv[1]):
    w = line.split()
    m = re.match(r"(.+)\.(\d+)\.glb$", w[1])
    ch[m.group(1)].append((int(m.group(2)), w[1], [float(v) for v in w[2:8]]))
print("-- The pieces cut into chunks by tools/fracture.py: each chunk a body of its own, laid where its")
print("-- part of the piece was. Per chunk: its file, its middle in the piece (x, y, z in the kit's units,")
print("-- y up) and its box (w, h, d). Written by tools/chunklist.py.")
print("return {")
for k in sorted(ch):
    print(f'    ["{k}"] = {{')
    for _, f, v in sorted(ch[k]):
        print(f'        {{ "art/castle/{f}", {v[0]:.4f}, {v[1]:.4f}, {v[2]:.4f}, {v[3]:.4f}, {v[4]:.4f}, {v[5]:.4f} }},')
    print("    },")
print("}")
