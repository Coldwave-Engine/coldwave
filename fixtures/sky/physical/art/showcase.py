"""Make showcase art with only Python's standard library. No kept pictures.
Reuses the fixture's glTF writer without executing its asset-generation statements.
"""
from pathlib import Path
import ast
import math
import struct
import zlib
import json
here = Path(__file__).resolve().parent
source = here.parents[1] / 'art/make.py'
module = ast.parse(source.read_text())
module.body = [node for node in module.body if isinstance(node, (ast.Import, ast.ImportFrom, ast.FunctionDef))]
writer = {}
exec(compile(module, str(source), 'exec'), writer)
writer['HERE'] = str(here)
write, box, prism = (writer[key] for key in ('write', 'box', 'prism'))
stone = (0.28, 0.22, 0.16, 1)
write('tower', [(stone, box(-2, 0, -2, 2, 18, 2)),
                ((0.15, 0.12, 0.10, 1), box(-2.7, 15, -2.7, 2.7, 16, 2.7))])
def cone(radius, bottom, top):
    faces = []
    for i in range(9):
        a, b = i * math.tau / 9, (i+1) * math.tau / 9
        n = (math.sin((a+b)/2), radius/(top-bottom), math.cos((a+b)/2))
        length = math.sqrt(sum(v*v for v in n))
        faces.append((tuple(v/length for v in n), [(radius*math.sin(a), bottom, radius*math.cos(a)),
                      (radius*math.sin(b), bottom, radius*math.cos(b)), (0, top, 0)]))
    return faces
write('tree', [((0.10, 0.065, 0.035, 1), prism(6, 0.25, 4)),
               ((0.045, 0.07, 0.045, 1), cone(2.5, 2, 8)+cone(1.9, 4.5, 10))])
write('pool', [((0.60, 0.73, 0.80, 1), box(-15, -0.2, -7, 15, 0, 7))])
sphere = json.loads((here / 'sphere.gltf').read_text())
for material in sphere['materials']:
    material['pbrMetallicRoughness']['baseColorFactor'] = [0.82, 0.85, 0.9, 1]
(here / 'silver.gltf').write_text(json.dumps(sphere, separators=(',', ':'))+'\n')
def chunk(name, data):
    return struct.pack('>I', len(data))+name+data+struct.pack('>I', zlib.crc32(name+data))
side, size, high = 128, 40000, 900
rows = bytearray()
for j in range(side):
    rows.append(0)
    z = -size/2+j*size/(side-1)
    for i in range(side):
        x = -size/2+i*size/(side-1)
        ridge = 0
        for depth, width, height, phase in [(-3500, 800, 400, 0), (-6800, 1200, 650, 1.7), (-12000, 1600, 850, 3)]:
            crest = 0.58+0.23*math.sin(x/650+phase)+0.12*math.sin(x/263+phase)+0.06*math.sin(x/101)
            ridge += height*crest*math.exp(-((z-depth)/width)**2)
        rows.extend(struct.pack('>H', round(min(ridge/high, 1)*65535)))
png = b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR', struct.pack('>IIBBBBB',side,side,16,0,0,0,0))
(here/'ridges.png').write_bytes(png+chunk(b'IDAT',zlib.compress(rows,9))+chunk(b'IEND',b''))
(here/'ridges.ground.toml').write_text('heights = "ridges.png"\nsize = [40000, 40000]\nlow = 0\nhigh = 900\n')
