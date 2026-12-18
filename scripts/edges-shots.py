#!/usr/bin/env python3
"""Compare kept 3D shots under proposed defaults, without accepting any picture.

python3 scripts/edges-shots.py --mode cull --out target/edges-gpu/cull.txt
Use --list to inventory only. Temporary project files are removed even on failure.
"""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib


def projects():
    for path in sorted(Path('fixtures').rglob('*.toml')):
        if '.frost' in path.parts or path.name.startswith('.edges-'):
            continue
        try:
            doc = tomllib.loads(path.read_text())
        except (ValueError, UnicodeError):
            continue
        shots = doc.get('shots', [])
        if doc.get('space') == '3d' and isinstance(doc.get('scene'), str) and shots:
            kept = [shot for shot in shots if (path.parent / 'shots' / (shot['name'] + '.png')).is_file()]
            if kept:
                yield path, kept


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mode', choices=['default', 'cull', 'samplers', 'both'], default='default')
    parser.add_argument('--out', type=Path)
    parser.add_argument('--list', action='store_true')
    args = parser.parse_args()
    lines = []
    for path, shots in projects():
        lines.append(f'## {path}: {", ".join(s["name"] for s in shots)}')
        if args.list:
            continue
        text = path.read_text()
        settings = f'cull = {str(args.mode in ["cull", "both"]).lower()}\nsamplers = {str(args.mode in ["samplers", "both"]).lower()}\n'
        if re.search(r'^\[render\]\s*$', text, re.M):
            text = re.sub(r'^\[render\]\s*$', '[render]\n' + settings.rstrip(), text, count=1, flags=re.M)
        else:
            text += '\n[render]\n' + settings
        name = None
        try:
            # These are fixture project files, not arbitrary user TOML: currently none
            # with kept shots declares cull/samplers. Detect a future duplicate explicitly.
            tomllib.loads(text)
            with tempfile.NamedTemporaryFile(mode='w', prefix='.edges-', suffix='.toml', dir=path.parent, delete=False) as temp:
                name = Path(temp.name)
                temp.write(text)
            result = subprocess.run(['target/debug/frost', 'check', '--shots', str(name)], text=True, capture_output=True,
                                    env={**os.environ, 'FROST_CACHE': 'target/frost-cache'})
            lines.extend([result.stdout.rstrip(), result.stderr.rstrip(), f'exit: {result.returncode}'])
            if 'E0201' in result.stderr + result.stdout:
                lines.append('STOP: no adapter; pixel changes are unmeasured, not zero.')
                break
        finally:
            if name is not None:
                name.unlink(missing_ok=True)
    output = '\n'.join(line for line in lines if line) + '\n'
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(output)
    else:
        print(output, end='')


if __name__ == '__main__':
    main()
