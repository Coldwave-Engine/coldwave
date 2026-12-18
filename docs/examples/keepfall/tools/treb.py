"""treb.py IN.glb OUT_DIR: Kenney's trebuchet in two, so its arm can swing: OUT/trebuchet-frame.glb
(the frame, wheels and the hanging weight's twin left out) and OUT/trebuchet-arm.glb (the arm and what
hangs from it, its pivot at its own origin). The same buffers and nodes; only the scene's roots change."""
import json, struct, sys, copy
def read(p):
    b = open(p, 'rb').read(); n = struct.unpack_from('<I', b, 12)[0]
    return json.loads(b[20:20 + n]), b[20 + n:]
def write(p, j, rest):
    t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * ((4 - len(t) % 4) % 4)
    body = struct.pack('<II', len(t), 0x4E4F534A) + t + rest
    open(p, 'wb').write(struct.pack('<III', 0x46546C67, 2, 12 + len(body)) + body)
j, rest = read(sys.argv[1]); out = sys.argv[2]
root = j['nodes'][0]
names = [x.get('name') for x in j['nodes']]
arm = names.index('arm')
# The frame: the root without the arm and without the loose twins at the arm's height (4, 5).
f = copy.deepcopy(j)
f['nodes'][0]['children'] = [c for c in root['children'] if c != arm and not (names[c] in ('catapult', 'weight') and j['nodes'][c].get('translation', [0, 0, 0])[1] > 1.0)]
write(out + '/trebuchet-frame.glb', f, rest)
a = copy.deepcopy(j)
a['nodes'][arm].pop('translation', None)
a['scenes'][a.get('scene', 0)]['nodes'] = [arm]
write(out + '/trebuchet-arm.glb', a, rest)
print('arm at', j['nodes'][arm].get('translation'))
