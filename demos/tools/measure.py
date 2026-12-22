#!/usr/bin/env python3
"""Measure three sizes with frost bench; all tuned projects live in a temporary folder.

Default: all demos. --draw includes offscreen drawing; --profile records a separate
stdio run for call-site evidence. JSON contains original frost bench reports plus
machine/build/command metadata. No Cargo, network or third-party Python package.
Paths are written as this machine has none: the checkout's from its top, the temporary
folder as $TMPDIR, so a result can be committed and published.
"""
import argparse
import datetime
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile
from session import ROOT, Session

CASES = {'bunnymark': ('count', [100, 1000, 5000], 360),
         'boids': ('count', [64, 256, 1024], 360),
         'pyramid': ('layers', [4, 8, 12], 900)}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--frost', type=Path, default=ROOT / 'target/debug/frost')
parser.add_argument('--build', required=True, help='Label the actual binary: debug or release')
parser.add_argument('--demo', choices=CASES)
parser.add_argument('--sizes', type=int, nargs='+', help='Override sizes for one --demo')
parser.add_argument('--csharp', action='store_true', help='Measure C# boids')
parser.add_argument('--columns', action='store_true', help='Measure the Luau column variant under the same main.luau name')
parser.add_argument('--draw', action='store_true')
parser.add_argument('--profile', action='store_true')
parser.add_argument('--out', type=Path)
parser.add_argument('--projects', type=Path,
                    help='Write each tuned project into its own folder here (DEMO-SIZE) and measure nothing: '
                         'what scripts/phone-bench and a page measure, the same steps as here')
args = parser.parse_args()
if not args.out and not args.projects:
    parser.error('--out or --projects is required')
if args.sizes and not args.demo:
    parser.error('--sizes requires --demo')
if args.csharp and args.demo != 'boids':
    parser.error('--csharp requires --demo boids')
if args.columns and (args.csharp or args.demo not in ('bunnymark', 'boids')):
    parser.error('--columns requires --demo bunnymark or --demo boids, without --csharp')
frost = args.frost.resolve()


def unmachined(value, tmp=None):
    """VALUE with the checkout and the temporary folder taken out of every text in it."""
    if isinstance(value, dict):
        return {k: unmachined(v, tmp) for k, v in value.items()}
    if isinstance(value, list):
        return [unmachined(v, tmp) for v in value]
    if not isinstance(value, str):
        return value
    # A program outside the checkout is named by its file name alone.
    if not frost.is_relative_to(ROOT):
        value = value.replace(str(frost), frost.name)
    if tmp is not None:
        for name in {str(tmp), os.path.realpath(tmp)}:
            value = value.replace(name, '$TMPDIR/' + Path(tmp).name)
    for name in {str(ROOT), os.path.realpath(ROOT)}:
        value = value.replace(name + os.sep, '')
    return value


result = dict(date=datetime.datetime.now(datetime.timezone.utc).isoformat(),
              machine=platform.platform(), cpu=platform.processor(), build=args.build,
              frost=unmachined(str(frost)), draw=args.draw, csharp=args.csharp, columns=args.columns, runs=[])
env = dict(os.environ, FROST_CACHE=str(ROOT / 'target/frost-cache'))
if args.out:
    args.out.parent.mkdir(parents=True, exist_ok=True)
for demo in ([args.demo] if args.demo else CASES):
    key, sizes, steps = CASES[demo]
    for size in (args.sizes or sizes):
        with tempfile.TemporaryDirectory(prefix='frost-demo-') as tmp:
            folder = Path(tmp) / demo
            shutil.copytree(ROOT / 'demos' / demo, folder, ignore=shutil.ignore_patterns('.frost', 'shots'))
            if args.columns:
                shutil.copyfile(folder / 'columns.luau', folder / 'main.luau')
            project = folder / 'game.toml'
            source = (folder / ('csharp.toml' if args.csharp else 'game.toml')).read_text()
            source, matched = re.subn(rf'(?m)^({key} = \{{ value = )\d+', rf'\g<1>{size}', source)
            assert matched == 1, f'no unique tuning.{key}'
            # A size past the tuning's `max` raises it: a project refuses a value outside.
            source = re.sub(rf'(?m)^({key} = \{{.*max = )(\d+)', lambda m: m[1] + str(max(size, int(m[2]))), source)
            # Constant populations for measurements; interactive addition is exercised
            # by the gate replay. Boids keeps its gather pulse; pyramid keeps its shot. The
            # recording is as long as the run, no key pressed, so a phone's `--measure` and a
            # page's `frost.frames` play the steps `frost bench` does.
            if demo == 'bunnymark':
                source = re.sub(r'(?m)^recording = .*$', f'recording = [{{ steps = {steps} }}]', source)
            project.write_text(source)
            if args.projects:
                kept = args.projects / f'{demo}-{size}{"-columns" if args.columns else ""}'
                shutil.rmtree(kept, ignore_errors=True)
                shutil.copytree(folder, kept)
                print(f'{demo} {key}={size}: {kept / "game.toml"}', flush=True)
                continue
            command = [str(frost), 'bench', '--json', '--steps', str(steps), '--warm', '30']
            if args.draw:
                command.append('--draw')
            command.append(str(project))
            run = subprocess.run(command, env=env, capture_output=True, text=True, timeout=300)
            row = dict(demo=demo, tuning={key: size}, command=command,
                       exit_code=run.returncode, stderr=run.stderr, project=source)
            if run.returncode == 0:
                row['bench'] = json.loads(run.stdout)
            else:
                row['stdout'] = run.stdout
            if run.returncode == 0 and args.profile:
                with Session(frost, project) as session:
                    session.ask('game.seek', step=steps)
                    row['profile'] = session.ask('profile.steps', **{'from': 31, 'to': steps, 'totals': True, 'worst': 3})
            result['runs'].append(unmachined(row, tmp))
            args.out.write_text(json.dumps(result, indent=2) + '\n')
            print(f'{demo} {key}={size}: {"measured" if run.returncode == 0 else run.stderr.strip()}', flush=True)

# A 60 Hz claim uses the full measured frame, including draw when requested.
bunnies = [r for r in result['runs'] if r['demo'] == 'bunnymark' and r['exit_code'] == 0]
if bunnies:
    held = []
    for row in bunnies:
        game = row['bench']['games'][0]
        frame = next(s for s in game['spans_ms'] if s['name'] == 'frame')
        if frame['p99'] <= 1000 / 60:
            held.append(row['tuning']['count'])
    label = 'offscreen frame' if args.draw else 'simulation only (drawing unmeasured)'
    print(f'Bunnymark: largest tested count with p99 <= 16.667 ms: {max(held) if held else "none"}; {label}')
if any(r['exit_code'] != 0 for r in result['runs']):
    raise SystemExit(1)
