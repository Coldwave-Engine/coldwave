"""notes.py PACKS_DIR: writes a source note (NAME.from.toml) beside every brought file of the game:
Kenney's packs (CC0), the waves (CC0), Fraunces (OFL), and what the tools here made of them. PACKS_DIR
holds each pack as downloaded and unpacked, by its name on kenney.nl (castle-kit/x, ...), with
waves/ and fraunces/; the notes record each file's SHA-256 as it came."""
import hashlib, os, re, sys
G = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
DL = sys.argv[1]
PACKS = {
    "castle": ("Castle Kit (2.0)", "castle-kit", "Models/GLB format/"),
    "town": ("Fantasy Town Kit", "fantasy-town-kit", "Models/GLB format/"),
    "pirate": ("Pirate Kit", "pirate-kit", "Models/GLB format/"),
    "folk": ("Mini Characters", "mini-characters", "Models/GLB format/"),
}
SOUNDS = {"impact": "impact-sounds", "rpg": "rpg-audio", "scifi": "sci-fi-sounds", "ui": "interface-sounds"}
def sha(p): return hashlib.sha256(open(p, "rb").read()).hexdigest()
def note(path, **kv):
    with open(path + ".from.toml", "w") as f:
        f.write('by = "brought"\n')
        for k, v in kv.items(): f.write(f'{k} = "{v}"\n')
n = 0
for kit, (pack, slug, sub) in PACKS.items():
    d = os.path.join(G, "art", kit)
    if not os.path.isdir(d): continue
    for root, _, files in os.walk(d):
        for fn in files:
            if fn.endswith(".from.toml"): continue
            p = os.path.join(root, fn); rel = os.path.relpath(p, d)
            m = re.match(r"(.+)\.(\d+)\.glb$", fn)
            src = (m.group(1) + ".glb") if m else rel
            if fn.startswith("trebuchet-"): src = "sige-trebuchet.glb".replace("sige", "siege")
            orig = os.path.join(DL, slug, "x", sub, src)
            if not os.path.exists(orig): orig = os.path.join(DL, slug, "x", "Models", src)
            changes = (f"cut from the pack's {src} by tools/fracture.py (Blender): chunk {m.group(2)}, its cut faces filled with the piece's own stone; nothing else changed"
                       if m else ("split from the pack's siege-trebuchet.glb by tools/treb.py: " + ("its arm alone, pivot at its origin" if "arm" in fn else "its frame, the arm left out") + "; nothing remodelled" if fn.startswith("trebuchet-") else "as it came"))
            note(p, author="Kenney", pack=pack, url=f"https://kenney.nl/assets/{slug}", downloaded=f"https://kenney.nl/assets/{slug}",
                 file=sub + src, licence="CC0-1.0", changes=changes, came="sha256:" + sha(orig))
            n += 1
for fn in os.listdir(os.path.join(G, "sounds")):
    if fn.endswith(".from.toml"): continue
    m = re.match(r"wave_(\d)\.ogg$", fn)
    if m:
        src = f"wave_0{m.group(1)}_cc0-18363__jasinski__alkaibeach.flac"
        note(os.path.join(G, "sounds", fn), author="jasinski (freesound.org), prepared by AK Game Audio", pack="Beach Ocean Waves",
             url="https://opengameart.org/content/beach-ocean-waves", downloaded="https://opengameart.org/content/beach-ocean-waves",
             file=src, licence="CC0-1.0", changes="FLAC to Ogg Vorbis (ffmpeg), 44.1 kHz stereo, faded in 0.3 s and out 0.6 s",
             came="sha256:" + sha(os.path.join(DL, "waves", src))); n += 1
        continue
    p = os.path.join(G, "sounds", fn)
    for slug, pack in (("impact-sounds", "Impact Sounds"), ("rpg-audio", "RPG Audio"), ("sci-fi-sounds", "Sci-fi Sounds"), ("interface-sounds", "Interface Sounds")):
        for base in (os.path.join(DL, slug),):
            o = os.path.join(base, "x", "Audio", fn)
            if os.path.exists(o):
                note(p, author="Kenney", pack=pack, url=f"https://kenney.nl/assets/{slug}", downloaded=f"https://kenney.nl/assets/{slug}",
                     file="Audio/" + fn, licence="CC0-1.0", changes="as it came", came="sha256:" + sha(o)); n += 1; break
        else: continue
        break
for fn in ("Fraunces-Display.ttf", "Fraunces-Text.ttf"):
    p = os.path.join(G, "fonts", fn)
    if os.path.exists(p):
        w = "700, opsz 72, SOFT 100" if "Display" in fn else "600, opsz 24, SOFT 50"
        note(p, author="The Fraunces Project Authors (Undercase Type)", pack="Fraunces", url="https://github.com/google/fonts/tree/main/ofl/fraunces",
             downloaded="https://github.com/google/fonts/tree/main/ofl/fraunces", file="Fraunces[SOFT,WONK,opsz,wght].ttf", licence="OFL-1.1",
             changes=f"the variable font fixed at weight {w}, WONK 0, and cut to Latin-1 (fontTools)", came="sha256:" + sha(os.path.join(DL, "fraunces", "Fraunces.ttf"))); n += 1
print("notes", n)
