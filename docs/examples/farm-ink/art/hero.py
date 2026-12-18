"""blender -b --factory-startup -P hero.py -- OUTFIT.gltf ANIMATIONS.glb OUT.glb CLIP[=name]...

A Quaternius outfit character (Modular Character Outfits) with the named clips of the
Universal Animation Library, which is made for the same skeleton, as one glTF binary.
Nothing is remodelled. The base colour pictures are kept, made 1024 a side and JPEG; the
normal and roughness pictures are left out (the game draws it flat, with a line round it)."""
import sys
from pathlib import Path
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
outfit, library, out = args[0], args[1], args[2]
wanted = dict((c.split("=") + [c.split("=")[0].lower()])[:2] for c in args[3:])

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=outfit)
hero_objects = list(bpy.context.scene.objects)
rig = next(o for o in hero_objects if o.type == "ARMATURE")
bpy.ops.import_scene.gltf(filepath=library)
for o in list(bpy.context.scene.objects):
    if o not in hero_objects:
        bpy.data.objects.remove(o, do_unlink=True)

# Base colour only, 1024 a side.
for m in bpy.data.materials:
    if not m.use_nodes:
        continue
    tree = m.node_tree
    bsdf = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if not bsdf:
        continue
    for name in ("Normal", "Roughness", "Metallic"):
        for link in list(bsdf.inputs[name].links):
            tree.links.remove(link)
    bsdf.inputs["Roughness"].default_value = 0.9
    bsdf.inputs["Metallic"].default_value = 0.0

for image in bpy.data.images:
    print("IMAGE", image.name, tuple(image.size))
    if max(image.size) > 1024:
        image.scale(1024, 1024)
        small = Path(out).with_name(f"_{Path(image.name).stem}.jpg")
        image.filepath_raw = str(small)
        image.file_format = "JPEG"
        image.save()
        image.reload()

# The second set of uvs (for light maps) is not read by the engine.
for o in hero_objects:
    if o.type == "MESH":
        while len(o.data.uv_layers) > 1:
            o.data.uv_layers.remove(o.data.uv_layers[-1])

if rig.animation_data is None:
    rig.animation_data_create()
rig.animation_data.action = None
for track in list(rig.animation_data.nla_tracks):
    rig.animation_data.nla_tracks.remove(track)
made = []
for action in bpy.data.actions:
    if action.name not in wanted:
        continue
    track = rig.animation_data.nla_tracks.new()
    track.name = wanted[action.name]
    strip = track.strips.new(wanted[action.name], int(action.frame_range[0]), action)
    try:
        strip.action_slot = action.slots[0]
    except Exception as error:  # older Blender: no slots
        print("slot:", error)
    made.append(f"{wanted[action.name]}:{(action.frame_range[1] - action.frame_range[0]) / bpy.context.scene.render.fps:.2f}s")

bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_animations=True, export_yup=True,
                          export_extras=False, export_cameras=False, export_lights=False,
                          export_animation_mode="NLA_TRACKS", export_image_format="JPEG", export_jpeg_quality=85,
                          export_vertex_color="NONE", export_tangents=False, export_morph=False,
                          export_optimize_animation_size=True)
print("MADE", Path(out).name, " ".join(made))
