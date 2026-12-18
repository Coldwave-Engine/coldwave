#!/usr/bin/env python3
"""Fixed populations, same 360-step run, first 30 samples discarded; no drawing.
Run after building the release fusion_bench example. Temporary copies omit only
interactive add input and change initial count; the authored demo is unchanged.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser()
parser.add_argument('--bench', default='target/release/examples/fusion_bench')
parser.add_argument('--out', default='/tmp/fusion-measurements.json')
parser.add_argument('--module', default='/tmp/bunnymark-fusion-module')
args = parser.parse_args()
source = Path(__file__).resolve().parent
bench = str(Path(args.bench).resolve())
results = {'platform': subprocess.check_output(['uname', '-a'], text=True).strip(),
           'started': time.strftime('%Y-%m-%d %H:%M:%S %z'), 'runs': []}
for count in [1000, 5000, 20000, 100000]:
    for game in ['scalar', 'game']:
        with tempfile.TemporaryDirectory(prefix='frost-fusion-bench-') as temp:
            dest = Path(temp)
            for file in source.iterdir():
                if file.is_file() and file.suffix in ['.toml', '.luau', '.cs']:
                    shutil.copy2(file, dest / file.name)
            shutil.copytree(source / 'art', dest / 'art')
            project = dest / (game + '.toml')
            text = project.read_text().replace('value = 100, min = 1', f'value = {count}, min = 1')
            text = text.replace('recording = [{ steps = 39 }, { steps = 5, add = 1 }]', 'recording = []')
            project.write_text(text)
            command = [bench, str(project)]
            if game == 'game' and count == 1000: command.append(args.module)
            load = os.getloadavg()
            ran = subprocess.run(command, text=True, capture_output=True)
            row = {'count': count, 'runtime': 'Luau scalar' if game == 'scalar' else '.NET + Luau kicks',
                   'load': load, 'exit': ran.returncode, 'stdout': ran.stdout, 'stderr': ran.stderr}
            results['runs'].append(row)
            print(json.dumps(row), flush=True)
            Path(args.out).write_text(json.dumps(results, indent=2) + '\n')
