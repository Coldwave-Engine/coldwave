"""Assemble this fixture's self-contained art from the engine's existing test models."""
from pathlib import Path
import shutil
here = Path(__file__).resolve().parent
fixtures = here.parents[2]
for source, name in [("sky/art/field.gltf", "field.gltf"), ("sky/art/house.gltf", "house.gltf"),
                     ("materials/art/plain.gltf", "sphere.gltf")]:
    shutil.copyfile(fixtures / source, here / name)
