# The Coldwave editor

The Coldwave editor is a desktop app where you see your game running and judge it. Agents
write the game's files; you watch the result, play it, point at what is wrong and decide
what is kept.

<!--source-->
> **Note.** There is no download of the editor yet: you build it from its source
> ([Install and first launch](install.md)). These pages describe the editor as it is built
> today; a part that is not finished is marked **coming next**. It has been run on macOS on
> Apple silicon only: the Windows and Linux keys on these pages are what the source
> defines, untried.
<!--/source-->
<!--no-source-->
> **Note.** There is no download of the editor yet: it comes with a later release.
> These pages describe the editor as it is built
> today; a part that is not finished is marked **coming next**.
<!--/no-source-->

![The Coldwave editor with a game open: the things of the scene at the left, the game in the middle, the Inspector and the conversation at the right, and the timeline under the game](img/window.jpg)

New to the editor? [Get started with the editor](../guide/start/editor.md) takes ten
minutes: open a finished game, play it, go back, change a thing and judge an agent's change.

## What each page is for

Every page has the same shape: what it is, a picture of it, the clicks, and how you know
it worked.

| You want to | Page |
| --- | --- |
| Know what the first start asks | [Install and first launch](install.md) |
| Find your way round the window | [A tour of the window](tour.md) |
| Get into a game | [Open or start a game](open.md) |
| Play, stop, go back, record a test | [Play, pause, step and go back](play.md) |
| Change a thing by hand | [Scene editing](scene.md) |
| See and bring in pictures and sounds | [Assets](assets.md) |
| Read or write a script | [Code](code.md) |
| Find out why something happens | [Debugging](debugging.md) |
| Direct agents and judge their changes | [Working with agents](agents.md) |
| Give the game to someone | [Export](export.md) |
| Look up a key or a setting | [Keyboard shortcuts](shortcuts.md), [Settings reference](settings.md) |
| Understand a message | [Troubleshooting](troubleshooting.md) |

## The editor and `frost`

The editor has no engine of its own: it starts `frost`, the engine's command-line tool,
for your game and shows what it answers. So:

- A test that passes in the editor passes on the command line.
- Your game stays a folder of text files that you or an agent could write by hand. The
  formats of those files are in the [reference](../reference/index.md).

## Words these pages use

| Word | Means |
| --- | --- |
| Thing | An entity of the game: the player, a coin, a light |
| Part | A component of a thing: its Transform, its Sprite, one your game declares |
| Step | One fixed tick of the game; sixty a second |
| Run | The steps played from the start, with the keys that were held |
| On trial | A change to the game's files that waits for your **Keep** or **Not this one** |
