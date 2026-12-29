# Games to start from

Each template is a finished small game: `frost new mygame --template NAME` copies one for
you to change, and `frost new --list` names them all. Those in 2D play in the
[Showcase](../showcase.md#templates-you-can-play-here), as the engine exports them. An export plays the run its template was recorded with:
Cinder's comes to the checksum `{{facts:templates.platformer.test.checksum}}` on the desktop and in both of the
browser's players, WebGPU and WebGL2 (`frost test --exported web`).
[A first-person game, from its template](../walk/first-person.md) walks through Flint and plays it.

| Template | What it is | What it shows you | Recorded run | Web download, gzip |
| --- | --- | --- | --- | --- |
| `pong` | Two paddles and a ball for two players on one keyboard | The smallest whole game: one scene, one script | {{facts:templates.pong.test.steps|n}} steps | {{facts:templates.pong.web.webgpu.gzip|mb}} (WebGPU) |
| `platformer` | Cinder: a side-scroller with a tilemap level, a camera, enemies, pickups, lives and music | A 2D level, a camera that follows, music | {{facts:templates.platformer.test.steps|n}} steps | {{facts:templates.platformer.web.webgpu.gzip|mb}} (WebGPU) |
| `arena` | Vigil: one screen, waves of enemies, shooting, a score and lives | Spawning waves and keeping score | {{facts:templates.arena.test.steps|n}} steps | {{facts:templates.arena.web.webgpu.gzip|mb}} (WebGPU) |
| `breaker` | A brick breaker with three levels, capsules and a combo | Levels as separate scenes | {{facts:templates.breaker.test.steps|n}} steps | {{facts:templates.breaker.web.webgpu.gzip|mb}} (WebGPU) |
| `shooter` | The Last Lamplighter: a top-down shooter aimed with the pointer, four waves and a boss | Aiming with the mouse | {{facts:templates.shooter.test.steps|n}} steps | {{facts:templates.shooter.web.webgpu.gzip|mb}} (WebGPU) |
| `ballast` | A physics puzzle in three rooms: a crate on a switch, a lift, a seesaw, a drawbridge on a chain | 2D physics: a switch, a lift, a chain | {{facts:templates.ballast.test.steps|n}} steps | {{facts:templates.ballast.web.webgpu.gzip|mb}} (WebGPU) |
| `embers` | A third-person arena in 3D: gather eight embers and keep clear of two wardens | 3D, a following camera, touch controls | {{facts:templates.embers.test.steps|n}} steps | {{facts:templates.embers.web.webgpu.gzip|mb}} (WebGPU) |
| `flint` | A first-person target range in 3D: three waves of targets, one pistol, a walkway up a ramp | First person: mouse look, hitscan, a held pistol, tuning | {{facts:templates.flint.test.steps|n}} steps | {{facts:templates.flint.web.webgpu.gzip|mb}} (WebGPU) |
| `blank` | One square that moves | A project file with every key written out | {{facts:templates.blank.test.steps|n}} steps | {{facts:templates.blank.web.webgpu.gzip|mb}} (WebGPU) |

Every template comes with a recorded run, so `frost test` tells you at once whether a
change altered how it plays. Each exports to iPhone and Android with one command,
`frost export ios` or `frost export android` (with Xcode or the Android SDK). Runs and sizes:
`frost` {{facts:engine.version}} {{facts:engine.revision}}, {{facts:measured}}.

**Keepfall** is no template but an example in 3D, with its code to read: a castle on a sea
cliff brought down by a trebuchet, every wall, tower and roof a body of the physics
([docs/examples/keepfall](../../examples/keepfall/README.md)). Its models and sounds are free
ones ([credits](../credits.md)).

## What a browser downloads

How a host compresses decides the size. Pong, on WebGPU, whole (page, player and game):

| How it is sent | Size |
| --- | --- |
| As this site sends it, with the host's own Brotli (frost 0.5.5) | 2.0 MB |
| With gzip | {{facts:templates.pong.web.webgpu.gzip|mb}} |
| At the strongest Brotli, made ahead of time | {{facts:templates.pong.web.webgpu.brotli|mb}} |
