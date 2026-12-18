"""blender -b --factory-startup -P fbx2glb.py -- OUT_DIR [--split] FILE.fbx...

Each FBX as OUT_DIR/name.glb, nothing remodelled: imported and written out as glTF binary.
What is put right on the way: the old FBX materials come in with alpha 0 (drawn, they
would be invisible), so every material is made opaque; corner colours and uvs, which
these untextured models do not use, are dropped;
static meshes have rotation and scale applied, so a model stands y up at 1 unit = 1 metre;
clips are named by their last word in lower case ("Armature|Armature|Walk" -> "walk").
--white NAME makes the material NAME near white, for a game's `Tints` to colour.
--split writes each object of a file as its own name_part.glb at the origin and prints
where it stood (a windmill's blades, to turn them)."""
import sys
from pathlib import Path
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
out = Path(args[0])
split = "--split" in args
white = [args[i + 1] for i, a in enumerate(args) if a == "--white"]
out.mkdir(parents=True, exist_ok=True)


def export(path, rigged, selected=False):
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", export_apply=not rigged,
                              export_animations=rigged, export_yup=True, export_extras=False,
                              export_cameras=False, export_lights=False, use_selection=selected,
                              export_vertex_color="NONE", export_texcoords=False, export_animation_mode="ACTIONS",
                              export_force_sampling=True, export_optimize_animation_size=True)


for src in [a for a in args[1:] if a.lower().endswith(".fbx")]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=src)
    objs = list(bpy.context.scene.objects)
    rigged = any(o.type == "ARMATURE" for o in objs)
    for m in bpy.data.materials:
        m.use_nodes = True
        for n in m.node_tree.nodes:
            if n.type == "BSDF_PRINCIPLED":
                n.inputs["Alpha"].default_value = 1.0
                for link in list(n.inputs["Alpha"].links):
                    m.node_tree.links.remove(link)
                n.inputs["Roughness"].default_value = max(n.inputs["Roughness"].default_value, 0.8)
                n.inputs["Metallic"].default_value = 0.0
                if m.name in white:
                    n.inputs["Base Color"].default_value = (0.8, 0.8, 0.8, 1.0)
        if "." in m.name and m.name.rsplit(".", 1)[1].isdigit() and not m.name.startswith("Material"):
            m.name = m.name.rsplit(".", 1)[0]
    for o in objs:
        if o.type == "MESH":
            while o.data.color_attributes:
                o.data.color_attributes.remove(o.data.color_attributes[0])
    if not rigged:
        bpy.ops.object.select_all(action="DESELECT")
        for o in objs:
            if o.type == "MESH":
                o.select_set(True)
                bpy.context.view_layer.objects.active = o
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    for a in bpy.data.actions:
        a.name = a.name.split("|")[-1].lower()
    name = Path(src).stem
    if split and not rigged:
        for o in objs:
            if o.type != "MESH":
                continue
            at = tuple(round(v, 4) for v in o.matrix_world.translation)
            bpy.ops.object.select_all(action="DESELECT")
            o.select_set(True)
            o.location = (0, 0, 0)
            part = o.name if o.name.lower().startswith(name.lower().replace("_", "")[:4]) else f"{name}_{o.name}"
            export(out / f"{part}.glb", False, selected=True)
            # Blender is z up; glTF y up: (x, y, z) -> (x, z, -y)
            print("PART", name, part, "at_gltf", (at[0], at[2], -at[1]))
    else:
        export(out / f"{name}.glb", rigged)
    acts = [f"{a.name}:{(a.frame_range[1] - a.frame_range[0]) / 24:.2f}s" for a in bpy.data.actions]
    print("MADE", name, "rigged" if rigged else "static", " ".join(acts))
