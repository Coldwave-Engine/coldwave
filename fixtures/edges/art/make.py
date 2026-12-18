"""Small original geometry and PNGs for edges, material sides and sampler tests."""
import base64
import json
from pathlib import Path
import struct
import zlib

HERE = Path(__file__).resolve().parent

def png(name, mask):
    side = 32
    rows = bytearray()
    for y in range(side):
        rows.append(0)
        for x in range(side):
            light = (x // 4 + y // 4) % 2 == 0
            alpha = max(0, min(255, int((11.7 - ((x-15.5)**2+(y-15.5)**2)**.5)*100 + 128))) if mask else 255
            rows.extend((235 if light else 30, 170 if light else 60, 65 if light else 115, alpha))
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind+data))
    data = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', side, side, 8, 6, 0, 0, 0))
    (HERE/name).write_bytes(data + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b''))

def model(name, double=False, mask=False, wrap=10497, minimum=9987, mag=9729, uv=1):
    vertices = [-.45,-.45,0, .45,-.45,0, .45,.45,0, -.45,.45,0]
    coords = [0,uv, uv,uv, uv,0, 0,0]
    raw = struct.pack('<12f8f6H', *vertices, *coords, 0,1,2,0,2,3)
    doc = {'asset': {'version':'2.0'},
           'buffers':[{'byteLength':len(raw),'uri':'data:application/octet-stream;base64,'+base64.b64encode(raw).decode()}],
           'bufferViews':[{'buffer':0,'byteLength':48},{'buffer':0,'byteOffset':48,'byteLength':32},{'buffer':0,'byteOffset':80,'byteLength':12}],
           'accessors':[{'bufferView':0,'componentType':5126,'count':4,'type':'VEC3'}, {'bufferView':1,'componentType':5126,'count':4,'type':'VEC2'}, {'bufferView':2,'componentType':5123,'count':6,'type':'SCALAR'}],
           'images':[{'uri':'mask.png' if mask else 'grid.png'}],
           'samplers':[{'wrapS':wrap,'wrapT':wrap,'magFilter':mag,'minFilter':minimum}],
           'textures':[{'source':0,'sampler':0}],
           'materials':[{'name':name,'doubleSided':double,'alphaMode':'MASK' if mask else 'OPAQUE','alphaCutoff':.5,
                         'pbrMetallicRoughness':{'baseColorTexture':{'index':0},'metallicFactor':0,'roughnessFactor':.8}}],
           'meshes':[{'name':name,'primitives':[{'attributes':{'POSITION':0,'TEXCOORD_0':1},'indices':2,'material':0}]}]}
    (HERE/(name+'.gltf')).write_text(json.dumps(doc, indent=2)+'\n')

png('grid.png', False)
png('mask.png', True)
model('single')
model('double', double=True)
model('mask', double=True, mask=True)
model('repeat', uv=4)
model('mirror', wrap=33648, uv=4)
model('clamp', wrap=33071, minimum=9728, mag=9728, uv=4)
