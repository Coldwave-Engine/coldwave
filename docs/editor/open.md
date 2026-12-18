# Open or start a game

The editor opens on the start screen. There are three ways into a game: continue one of
yours, start from a finished game, or open a folder.

![The start screen: the game you left in front with Continue, your games as cards under it, and the finished games to start from at the right](img/start-dark.webp)

## Continue where you left

1. The game you last worked on stands in front, as it looked. Press **Continue**.
2. Or press any card under **Your games**. Move the pointer across a card first and its
   recorded run plays under the pointer.

**How you know it worked.** The line beside **Continue** said what would happen, and it
did: *replays your session to 0:06.4* puts the game at the moment you left it; *it opens
at the start* means the files changed since, so that moment cannot be reached.

Above **Your games**, the count says how many were opened here and how many were found on
this computer; **Look again** looks for games again, and **Show all** lists every one.

Under the game you left, **While you were away** lists what the agents did since you last
looked: their conversations, and the engine's verdicts on their changes. Press a line to
open the game there; see [Working with agents](agents.md).

## Start from a finished game

The finished games at the right come with the engine. Each is a whole small game whose
test passes: a platformer, a physics puzzle, a brick breaker, an arcade screen, a top-down
shooter, a two-player paddle game, a 3D arena and an empty game.

1. Pick one. It comes to the front and plays there: press the picture and the keys are
   the game's. Nothing is made yet.
2. Type a name. It becomes the new game's folder.
3. Press **Make it and play**.

**How you know it worked.** The game opens running, and the transport reads **The run is
the test, and it passes**. The new folder is in your games folder (`~/Documents/Coldwave` unless you
changed it). If a folder of that name already holds files, the editor says so and makes
nothing.

To start from words instead, write the game in **Say the game you want** at the bottom of
the right column: the editor opens the nearest finished game running, and a coding agent
changes it. See [Working with agents](agents.md).

A switch at the head of the finished games turns the stage into the **Showcase**: larger
games made with Coldwave. One already on your computer opens from there; the editor
downloads nothing by itself.

## Open a folder

1. Press **Open a folder…** at the top of the start screen (or **Open a game…** in the
   game's menu).
2. Choose the folder. Any folder with a project file is a game. If the games are in
   folders inside it, the editor lists them and you choose one.

**How you know it worked.** The game is in the middle of the window. A folder with no
game near it gets **There is no game in** that folder, with **Make a game here** and
**Choose another folder…**.

## A game from elsewhere

A game's scripts run as it loads and on every step. So a folder the editor did not make is
asked about once, before anything of it runs: **Open *name* and let it run?**

1. Read the question: it shows the folder, its scripts and its scenes, read without
   running anything.
2. Press **Only read its files** (`Enter`) to open it with nothing running, or **Open and
   run** (`⌘↩` on macOS) to start it. `Esc` opens nothing.

**How you know it worked.** A game opened to read says so where the picture would be,
with **Open and run** to change your mind. A game you let run is not asked about again.

