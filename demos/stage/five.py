"""Five hands build one place at the same time, on one screen: the Stage.

    python3 demos/stage/five.py [--frost PATH] [--port N] [--open [GAME] [--hands NAME,...]]

It copies `docs/examples/farm-camp` to a folder of its own, takes the camp out of it (what is
left is the clearing, the sky and the wood) and serves it with `frost serve`. Five hands, each
with its own connection and its own copy that follows the Stage (`copy.make {for, follow}`),
put it back: each reads the files in its folder, changes them and saves them, as an agent does.
The page it prints shows the Stage: its picture, the name of the last hand on each thing, and
every edit as it comes. When all is built it checks the result and prints how long each save
took to be in the picture the page is given.

The hands here are scripted, and the page says so. With `--open` it makes the same five copies
and scripts nothing: it prints each one's folder and join file, for agents or people to work in.
`--open FOLDER` does so with a copy of the game in that folder, whole, and `--hands` names who
works there.
"""
import argparse
import http.server
import json
from pathlib import Path
import re
import shutil
import socket
import statistics
import subprocess
import tempfile
import threading
import time
import tomllib

ROOT = Path(__file__).resolve().parents[2]
CAMP = ROOT / 'docs/examples/farm-camp'
SCENE, SCRIPT = 'camp.toml', 'camp.luau'
KEPT = ('camera', 'sky', 'floor', 'ground')

LIGHTS = '* w))\n    end\n'
CAMERA = '    -- The camera: a slow arc'
FLAMES = '''    emit(find("flames"), 3)
    if n % 3 == 0 then emit(find("sparks"), 1) end
'''
ROUND = '''    -- The guard walks his round: the physics moves him and keeps him out of what is solid.
    state.paths = state.paths or {}
    walk.round(find("guard"), find("guard_body"), ROUND, dt, state.paths)
    -- The proof of it: how many steps he was inside something solid. It stays 0.
    state.inside = (state.inside or 0) + walk.inside(find("guard"), find("ground"))

'''

# What each hand does, a save a line: the things it puts there, `(SCRIPT, was, now)` for lines
# of the script it changes, or `{thing: (was, now)}` for a field. A
# thing whose maker first gives it another value is in FIRST.
WORK = {
    'fire': [('pit', 'pit_solid'), ('embers',), ('fire',), ('stand',), ('flames', 'sparks'),
             (SCRIPT, LIGHTS, LIGHTS + FLAMES), ('wood',)],
    'tents': [('tent_a',), ('tent_b',), ('tent_c',), ('bedroll',), ('seat_a',), ('seat_b',)],
    'light': [('post',), ('arm',), ('glass',), ('lantern',),
              {'tent_a': ('0xffffff', '0xa8b0c0')}, {'tent_b': ('0xffffff', '0xa8b0c0')},
              {'tent_c': ('0xffffff', '0xa8b0c0')}],
    'stores': [('barrel',), ('box',), ('chest',), ('sign',), ('horse', 'horse_solid'),
               {'bedroll': ('y = 0 }', 'y = 70 }')}],
    'people': [('friend', 'friend_body'), ('guard', 'guard_body'), ('helmet', 'pads'), ('lamp', 'lamp_light'),
               (SCRIPT, CAMERA, ROUND + CAMERA), {'friend_body': ('y = 0 }', 'y = 130 }')}],
}
FIRST = {'tent_a': ('0xa8b0c0', '0xffffff'), 'tent_b': ('0xa8b0c0', '0xffffff'), 'tent_c': ('0xa8b0c0', '0xffffff'),
         'bedroll': ('y = 70 }', 'y = 0 }'), 'friend_body': ('y = 130 }', 'y = 0 }')}

# A hand thinks this long between saves, and the Stage plays as many steps a picture as the time
# since the last one holds, up to this many.
PAUSE = 1.5
STEPS = 20
PLACE = ['Transform.x', 'Transform.y', 'Transform.z']


def things(scene):
    """The scene's things by name, each with its text and no comment beside it."""
    parts = re.split(r'(?m)^\[(\w+)\]\n', scene)
    return {name: re.sub(r'(?m)^#.*\n?', '', body).strip() for name, body in zip(parts[1::2], parts[2::2])}


def taken_out(folder):
    """Takes the camp out of the game in `folder`: what the hands put back, by name."""
    scene, script = folder / SCENE, folder / SCRIPT
    all_things = things(scene.read_text())
    put = [name for work in WORK.values() for save in work if type(save) is tuple and save[0] != SCRIPT for name in save]
    assert sorted((*put, *KEPT)) == sorted(all_things), 'WORK is not the things of the camp'
    scene.write_text('\n'.join(f'[{name}]\n{all_things[name]}\n' for name in KEPT))
    text = script.read_text()
    for lines in (FLAMES, ROUND):
        assert text.count(lines) == 1, 'camp.luau is not as WORK has it'
        text = text.replace(lines, '')
    script.write_text(text)
    # The recording is of the camp as it was.
    game = folder / 'game.toml'
    kept = re.sub(r'(?ms)^(shots|replay) = .*?$|^(checkpoints|work) = \[\n.*?^\]$', '', game.read_text())
    game.write_text(kept)
    return all_things


class Door:
    """A connection to the game: a request a line, and its answer."""

    def __init__(self, joining):
        host, port = joining['address'].rsplit(':', 1)
        self.stream = socket.create_connection((host, int(port))).makefile('rw', encoding='utf-8')
        self.ask('auth', token=joining['token'])

    def ask(self, method, **params):
        self.stream.write(json.dumps({'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params}) + '\n')
        self.stream.flush()
        answer = json.loads(self.stream.readline())
        if 'error' in answer:
            raise RuntimeError(f'{method}: {answer["error"]["message"]}')
        return answer['result']


class Screen:
    """What the page shows: the last picture of the Stage, who was last on what, the edits."""

    def __init__(self, door, hands, scripted):
        self.door, self.hands, self.scripted = door, hands, scripted
        self.after, self.last, self.parts, self.edits, self.waits = 0, {}, {}, [], []
        self.turn, self.shown, self.news = 0, None, threading.Condition()
        self.saved, self.took, self.drawn = [], [], []
        self.began = time.perf_counter()

    def look(self):
        """One picture more, and the edits found by then."""
        began = time.perf_counter()
        steps = min(max(round(60 * (began - self.began)), 1), STEPS)
        self.began = began
        # What is found by now is in the picture that is asked for next.
        step = self.door.ask('game.step', copy='stage', steps=steps)['step']
        said = self.door.ask('copy.stage', after=self.after)
        touched = {edit['at']['thing']: (edit['copy'], edit['n']) for edit in said['edits'] if 'thing' in edit['at']}
        self.last |= touched
        self.after, self.waits = said['n'], said['waits']
        self.edits = (self.edits + said['edits'])[-60:]
        picture = self.door.ask('frame.capture', copy='stage', fast=True)
        matrix, names = picture['view_projection'], []
        # Each question looks at every folder: one for all the places, and one more for a thing
        # that changed.
        rows = self.door.ask('world.query', copy='stage', limit=5000, fields=PLACE, **{'with': ['Transform']})
        places = {row['name']: row['components']['Transform'] for row in rows['entities'] if row['name'] in self.last}
        for name in places.keys() & touched:
            self.parts[name] = self.door.ask('world.get', copy='stage', entity=name)['components']
        carry = {parts['Parent']['of'] for name, parts in self.parts.items() if name in places and 'Parent' in parts}
        for name, at in places.items():
            # What is seen has a name: not what is on another thing, and is where that is, nor
            # what is only solid.
            parts = self.parts[name]
            if 'Parent' in parts or not (name in carry or parts.keys() & {'Mesh', 'Light', 'Emitter'}):
                continue
            hand, n = self.last[name]
            x, y, _, w = (sum(matrix[column * 4 + row] * value for column, value in
                              enumerate((at['x'], at['y'], at['z'], 1))) for row in range(4))
            if w > 0 and abs(x) < w and abs(y) < w:
                names.append({'thing': name, 'hand': hand, 'n': n, 'x': (x / w + 1) / 2, 'y': (1 - y / w) / 2})
        now = time.perf_counter()
        with self.news:
            self.turn += 1
            self.shown = {'turn': self.turn, 'step': step, 'png': picture['png'], 'names': names,
                          'edits': self.edits, 'waits': self.waits, 'hands': self.hands, 'scripted': self.scripted}
            self.news.notify_all()
            # A save is in the picture once an edit of its place by its hand came before it.
            came = {(edit['copy'], edit['at'].get('thing', edit['at']['file'])) for edit in said['edits']}
            for save in [save for save in self.saved if (save[0], save[1]) in came]:
                self.saved.remove(save)
                self.took.append(now - save[2])
        self.drawn.append(now - began)

    def wait(self, turn):
        with self.news:
            self.news.wait_for(lambda: self.turn > turn, timeout=10)
            return self.shown


def build(name, folder, door, work, put, screen, failed):
    """One hand at work. It knows its own folder and its own connection, and nothing else."""
    try:
        for save in work:
            time.sleep(PAUSE)
            # What an agent does after each change, and what brings the others' in.
            door.ask('game.info')
            if type(save) is dict:
                (thing, (was, now)), = save.items()
                path = folder / SCENE
                while was not in things(path.read_text()).get(thing, ''):
                    time.sleep(0.05)
                    door.ask('game.info')
                text = path.read_text()
                body = things(text)[thing]
                text, place = text.replace(body, body.replace(was, now)), thing
            elif save[0] == SCRIPT:
                path, place = folder / SCRIPT, SCRIPT
                text = path.read_text()
                assert text.count(save[1]) == 1, f'{name} finds no "{save[1]}"'
                text = text.replace(save[1], save[2])
            else:
                path, place = folder / SCENE, save[0]
                new = ''.join(f'\n[{thing}]\n{put[thing].replace(*FIRST.get(thing, ("", "")))}\n' for thing in save)
                text = path.read_text().rstrip('\n') + '\n' + new
            # Noted first: the Stage may have it before the next line here runs.
            with screen.news:
                screen.saved.append((name, place, time.perf_counter()))
            path.write_text(text)
        door.ask('game.info')
    except Exception as error:
        failed.append(f'{name}: {error}')


def served(screen):
    page = (Path(__file__).parent / 'page.html').read_bytes()

    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            looks = re.fullmatch(r'/look/(\d+)', self.path)
            if self.path != '/' and not looks:
                return self.send_error(404)
            body = json.dumps(screen.wait(int(looks[1]))).encode() if looks else page
            self.send_response(200)
            self.send_header('Content-Type', 'application/json' if looks else 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            try:
                self.end_headers()
                self.wfile.write(body)
            except ConnectionError:
                pass  # The page was closed.

        def log_message(self, *_):
            pass

    return Page


def told(times):
    times = sorted(1000 * took for took in times)
    return f'median {statistics.median(times):.0f} ms, worst {times[-1]:.0f} ms of {len(times)}'


def main():
    said = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    said.add_argument('--frost', default=ROOT / 'target/release/frost')
    said.add_argument('--port', type=int, default=8123)
    said.add_argument('--open', type=Path, nargs='?', const=CAMP, metavar='GAME',
                      help='script no hand: print where agents can work, in the camp or in the game of this folder')
    said.add_argument('--hands', type=lambda names: names.split(','), default=list(WORK), help='who works, with --open')
    args = said.parse_args()
    if not args.open and args.hands != list(WORK):
        said.error('--hands goes with --open')
    home = Path(tempfile.mkdtemp(prefix='stage-'))
    source = args.open or CAMP
    game, joining = home / 'game', home / 'join'
    shutil.copytree(source, game, ignore=shutil.ignore_patterns('shots', '.frost'))
    put = taken_out(game) if source == CAMP else {}
    engine = subprocess.Popen([str(args.frost), 'serve', '--join-file', str(joining), str(game / 'game.toml')],
                              stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        while not joining.exists():
            assert engine.poll() is None, 'frost serve did not start'
            time.sleep(0.05)
        owner = Door(json.loads(joining.read_text()))
        copies = {name: owner.ask('copy.make', **{'name': name, 'for': name, 'mode': 'trial', 'follow': True})
                  for name in args.hands}
        folders = {name: Path(made['folder']) for name, made in copies.items()}
        screen = Screen(owner, args.hands, not args.open)
        page = http.server.ThreadingHTTPServer(('127.0.0.1', args.port), served(screen))
        threading.Thread(target=page.serve_forever, daemon=True).start()
        print(f'the Stage: http://127.0.0.1:{page.server_port}/', flush=True)
        if args.open:
            print(f'the game: {game}, kept when this ends')
            for name, made in copies.items():
                print(f'{name}: work in {made["folder"]}, join with frost mcp --join-file {made["file"]}', flush=True)
            while True:
                screen.look()
        screen.look()
        failed, hands = [], []
        for name, work in WORK.items():
            door = Door(json.loads(Path(copies[name]['file']).read_text()))
            hands.append(threading.Thread(target=build, args=(name, folders[name], door, work, put, screen, failed)))
        began = time.perf_counter()
        for hand in hands:
            hand.start()
        while any(hand.is_alive() for hand in hands) or (screen.saved and not failed):
            screen.look()
        print(f'five hands, {len(screen.took)} saves, built in {time.perf_counter() - began:.1f} s')
        assert not failed, failed

        # Every hand's folder is given what came after its last command.
        screen.look()
        for name in WORK:
            owner.ask('game.info', copy=name)
        stage = Path(next(row['folder'] for row in owner.ask('copy.list')['copies'] if row['copy'] == 'stage'))
        assert not screen.waits, screen.waits
        whole = tomllib.loads((CAMP / SCENE).read_text())
        assert tomllib.loads((stage / SCENE).read_text()) == whole, f'{stage / SCENE} is not the camp'
        assert (stage / SCRIPT).read_text() == (CAMP / SCRIPT).read_text(), f'{stage / SCRIPT} is not the camp\'s'
        for name, folder in folders.items():
            for file in (SCENE, SCRIPT):
                assert (folder / file).read_bytes() == (stage / file).read_bytes(), f'{name} has another {file}'
        print('the Stage is the camp it was taken from, scene and script, and so is every hand\'s folder')
        print(f'from a save to the picture the page is given: {told(screen.took)}')
        print(f'a picture, with the steps before it: {told(screen.drawn)}', flush=True)
        while True:
            screen.look()
    except KeyboardInterrupt:
        pass
    finally:
        engine.stdin.close()
        engine.terminate()
        engine.wait()
        if not args.open:
            shutil.rmtree(home, ignore_errors=True)


if __name__ == '__main__':
    main()
