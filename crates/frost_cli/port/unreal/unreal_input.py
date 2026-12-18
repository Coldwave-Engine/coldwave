#!/usr/bin/env python3
"""Unreal's legacy input mappings (Config/DefaultInput.ini) as Coldwave's [input].

    python3 -I unreal_input.py UNREAL_PROJECT [--basic-keys]

Prints an `[input]` and `[input.keys]` block for game.toml: each ActionMapping is a
button action, each AxisMapping an axis action, its keys of scale -1 and +1 paired as
`{ negative, positive }`. Enhanced Input assets (IA_*.uasset) are binary: read them in the
editor and add their actions by hand. Standard library only; read only.
"""
import argparse
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "common"))

import coldwave_scene as cw  # noqa: E402

UE_KEYS = {"SpaceBar": "Space", "Enter": "Enter", "Tab": "Tab", "Escape": "Escape", "Left": "Left", "Right": "Right",
           "Up": "Up", "Down": "Down", "LeftMouseButton": "MouseLeft", "RightMouseButton": "MouseRight",
           "MiddleMouseButton": "MouseMiddle", "LeftShift": "ShiftLeft", "RightShift": "ShiftRight",
           "LeftControl": "ControlLeft", "RightControl": "ControlRight", "LeftAlt": "AltLeft", "RightAlt": "AltRight",
           "BackSpace": "Backspace", "Delete": "Delete",
           "Gamepad_FaceButton_Bottom": "PadA", "Gamepad_FaceButton_Right": "PadB", "Gamepad_FaceButton_Left": "PadX",
           "Gamepad_FaceButton_Top": "PadY", "Gamepad_LeftShoulder": "PadL1", "Gamepad_RightShoulder": "PadR1",
           "Gamepad_LeftTrigger": "PadL2", "Gamepad_RightTrigger": "PadR2", "Gamepad_Special_Left": "PadSelect",
           "Gamepad_Special_Right": "PadStart", "Gamepad_LeftThumbstick": "PadL3", "Gamepad_RightThumbstick": "PadR3",
           "Gamepad_DPad_Up": "PadUp", "Gamepad_DPad_Down": "PadDown", "Gamepad_DPad_Left": "PadLeft",
           "Gamepad_DPad_Right": "PadRight", "Gamepad_LeftX": "PadLeftX", "Gamepad_LeftY": "PadLeftY",
           "Gamepad_RightX": "PadRightX", "Gamepad_RightY": "PadRightY",
           "Zero": "0", "One": "1", "Two": "2", "Three": "3", "Four": "4", "Five": "5", "Six": "6", "Seven": "7",
           "Eight": "8", "Nine": "9"}


def key(name):
    if name in UE_KEYS:
        return UE_KEYS[name]
    if len(name) == 1 and name.isalpha():
        return name.upper()
    return cw.key_name(name)


def convert(ini_text):
    port = cw.Port("unreal", "/")
    axes = {}
    for m in re.finditer(r"^\+?(ActionMappings|AxisMappings)=\((.*)\)\s*$", ini_text, re.M):
        fields = dict(re.findall(r'(\w+)=("[^"]*"|[^,]*)', m.group(2)))
        name = fields.get("ActionName", fields.get("AxisName", "")).strip('"')
        action = re.sub(r"[^A-Za-z0-9_]+", "_", name).strip("_").lower()
        k = key(fields.get("Key", ""))
        if not action:
            continue
        if action not in port.actions:
            port.actions.append(action)
        if k is None:
            port.note("Config/DefaultInput.ini", "key %s of %s has no Coldwave name" % (fields.get("Key"), name), "")
            continue
        if m.group(1) == "AxisMappings":
            scale = float(fields.get("Scale", "1") or 1)
            if k.startswith("Pad") and k[-1] in "XY":
                axes.setdefault(action, {}).setdefault("sticks", []).append(k)
            else:
                axes.setdefault(action, {}).setdefault("neg" if scale < 0 else "pos", []).append(k)
            continue
        cur = port.keys.get(action, [])
        cur = cur if isinstance(cur, list) else [cur]
        if k not in cur:
            cur.append(k)
        port.keys[action] = cur
    for action, a in axes.items():
        binds = list(a.get("sticks", []))
        for n, p in zip(a.get("neg", []), a.get("pos", [])):
            binds.append({"negative": n, "positive": p})
        for p in a.get("pos", [])[len(a.get("neg", [])):]:
            binds.append(p)
        port.keys[action] = binds
    for action in list(port.keys):
        v = port.keys[action]
        if isinstance(v, list) and len(v) == 1:
            port.keys[action] = v[0]
    return port


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("project")
    ap.add_argument("--basic-keys", action="store_true")
    args = ap.parse_args(argv)
    path = os.path.join(args.project, "Config", "DefaultInput.ini")
    if not os.path.isfile(path):
        print("unreal_input: no Config/DefaultInput.ini; the project uses Enhanced Input only: add actions by hand", file=sys.stderr)
        return 2
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        port = convert(f.read())
    if args.basic_keys:
        port.drop_extended_keys()
    text = port.project_text("scene.toml", "")
    print(text[text.index("[input]"):] if "[input]" in text else "# no mappings found")
    for s, w, t in port.notes:
        print("# not converted: %s" % w, file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
