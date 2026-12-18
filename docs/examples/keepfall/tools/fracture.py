"""blender -b --factory-startup -P fracture.py -- IN.glb OUT_DIR NAME XCUTS YCUTS ZCUTS

Cuts one kit piece into chunks, each a closed solid of its own, for a game whose pieces break:
the piece's own triangles kept as they are, cut by straight planes (the X, Y and Z families:
comma-separated positions in the model's units, y up, "-" for none), and each cut face filled and
given the uv of the piece's own stone (its largest face's). Writes OUT_DIR/NAME.N.glb, each chunk
centred on its own box, and prints one line a chunk: its file, its middle in the piece and its box
(kit axes), so a game lays the chunk there and gives it a box collider that fits it exactly.

The pictures are left out by Blender and put back by glbpatch.py: the chunk names the same
`Textures/colormap.png` its piece did, so all chunks of a kit share one picture.
"""
import sys
from pathlib import Path
import bpy, bmesh
from mathutils import Vector

a = sys.argv[sys.argv.index("--") + 1:]
src, out, name = a[0], Path(a[1]), a[2]
fam = [[float(v) for v in s.split(",")] if s != "-" else [] for s in a[3:6]]
out.mkdir(parents=True, exist_ok=True)

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
bpy.ops.object.select_all(action="DESELECT")
for o in meshes:
    o.select_set(True)
bpy.context.view_layer.objects.active = meshes[0]
if len(meshes) > 1:
    bpy.ops.object.join()
obj = bpy.context.view_layer.objects.active
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
mat = obj.data.materials[0] if obj.data.materials else None

base = bmesh.new()
base.from_mesh(obj.data)
uvl = base.loops.layers.uv.active
# The stone's uv: the largest face's first corner.
big = max(base.faces, key=lambda f: f.calc_area())
stone_uv = big.loops[0][uvl].uv.copy() if uvl else None

axes = [Vector((1, 0, 0)), Vector((0, 0, 1)), Vector((0, -1, 0))]  # Blender is z up: kit y is Blender z
# Families: x cuts along Blender x, y cuts (height) along Blender z, z cuts along Blender -y.
def plane(axis_i, v):
    return axes[axis_i] * v, axes[axis_i].copy()

planes = []
for i, vs in enumerate(fam):
    planes.append([plane(i, v) for v in sorted(vs)])

def cell_ranges(k):
    # between plane j-1 and j, for j in 0..len
    return list(range(len(planes[k]) + 1))

def cut_keep(bm, co, no, keep_positive):
    geom = list(bm.verts) + list(bm.edges) + list(bm.faces)
    res = bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=no, clear_inner=keep_positive, clear_outer=not keep_positive)
    cut_edges = [e for e in res["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
    return cut_edges

n_out = 0
for ix in cell_ranges(0):
    for iy in cell_ranges(1):
        for iz in cell_ranges(2):
            bm = base.copy()
            cell = [ix, iy, iz]
            for k in range(3):
                ps = planes[k]
                j = cell[k]
                if j > 0:
                    co, no = ps[j - 1]
                    cut_keep(bm, co, no, True)
                if j < len(ps):
                    co, no = ps[j]
                    cut_keep(bm, co, no, False)
            if len(bm.faces) == 0:
                bm.free()
                continue
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
            boundary = [e for e in bm.edges if e.is_boundary]
            if boundary:
                made = bmesh.ops.holes_fill(bm, edges=boundary, sides=0)
                if made["faces"]:
                    bmesh.ops.triangulate(bm, faces=made["faces"])
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
            # Centre the chunk on its box, so a box collider of that size fits it.
            lo3 = [min(v.co[i] for v in bm.verts) for i in range(3)]
            hi3 = [max(v.co[i] for v in bm.verts) for i in range(3)]
            c = Vector([(lo3[i] + hi3[i]) / 2 for i in range(3)])
            bmesh.ops.translate(bm, verts=bm.verts, vec=-c)
            me = bpy.data.meshes.new(f"{name}.{n_out}")
            bm.to_mesh(me)
            bm.free()
            # caps: faces made by holes_fill have uv (0,0) on all corners: give them the stone's
            if me.uv_layers and stone_uv is not None:
                uv = me.uv_layers.active.data
                for poly in me.polygons:
                    ls = list(poly.loop_indices)
                    if all(uv[li].uv.length < 1e-9 for li in ls):
                        for li in ls:
                            uv[li].uv = stone_uv
            ob = bpy.data.objects.new(f"{name}.{n_out}", me)
            if mat:
                ob.data.materials.append(mat)
            bpy.context.scene.collection.objects.link(ob)
            bpy.ops.object.select_all(action="DESELECT")
            ob.select_set(True)
            bpy.context.view_layer.objects.active = ob
            path = out / f"{name}.{n_out}.glb"
            bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", use_selection=True, export_yup=True,
                                      export_image_format="NONE", export_materials="EXPORT", export_extras=False,
                                      export_cameras=False, export_lights=False, export_animations=False,
                                      export_tangents=False)
            size = [hi3[i] - lo3[i] for i in range(3)]
            # In the kit's axes (y up): offset (x, z, -y) and size (x, z, y) of Blender's.
            print(f"CHUNK {path.name} {c.x:.5f} {c.z:.5f} {-c.y:.5f} {size[0]:.5f} {size[2]:.5f} {size[1]:.5f}")
            bpy.data.objects.remove(ob)
            n_out += 1
print(f"CHUNKS {name} {n_out}")
