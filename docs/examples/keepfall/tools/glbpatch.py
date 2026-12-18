"""glbpatch.py ORIGINAL.glb CHUNK.glb...: gives each chunk its piece's material, texture, sampler and
picture (by uri), which Blender left out, so every chunk names the kit's one colormap."""
import json, struct, sys

def read(p):
    b = open(p, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    rest = b[20 + n:]
    return j, rest

def write(p, j, rest):
    t = json.dumps(j, separators=(',', ':')).encode()
    t += b' ' * ((4 - len(t) % 4) % 4)
    body = struct.pack('<II', len(t), 0x4E4F534A) + t + rest
    open(p, 'wb').write(struct.pack('<III', 0x46546C67, 2, 12 + len(body)) + body)

orig, _ = read(sys.argv[1])
for c in sys.argv[2:]:
    j, rest = read(c)
    for k in ('materials', 'textures', 'images', 'samplers'):
        if k in orig:
            j[k] = orig[k]
    for m in j.get('meshes', []):
        for pr in m['primitives']:
            pr['material'] = 0
    write(c, j, rest)
