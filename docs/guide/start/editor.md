# Get started with the editor

The editor is a desktop app with your game running in the middle of it. You play it,
stop it at any step, go back, pick a thing and change it, and ask an agent for a change
and judge it. In ten minutes you will have done each once.

<!--source-->
> **Note.** There is no download of the editor yet: you build it from its source, which
> takes a few commands ([Install and first launch](../../editor/install.md)), and it uses
> the `frost` you installed.
<!--/source-->
<!--no-source-->
> **Note.** The editor is not in the 0.5 download, which is the command line, `frost`.
> This page shows the editor as it is built today.
<!--/no-source-->

![The Coldwave editor with a game open: the things of the scene at the left, the game in the middle, the Inspector and the conversation at the right, and the timeline under the game](../../editor/img/window.jpg)

## 1. First launch

Start the app. Once, a short setup window offers to check the tools you use beside it;
press **Skip for now**, since none of them is needed to make a game. The window opens on
the start screen.

If the start screen says **No engine found**, press **Choose the engine…** and choose a
`frost` file ([Install](install.md)).

**How you know it worked.** The start screen lists the finished games that come with the
engine, and **Settings › Engine** names the engine in use and its version.

## 2. Open a finished game

1. Pick a finished game at the right of the start screen.
2. Give it a name and press **Make it and play**.

**How you know it worked.** The editor copies it into your games folder (`~/Documents/Coldwave`) and
starts it. Your own folder opens with **Open a folder…**.

![The start screen: the game you left, your games, and the finished games to start from at the right](../../editor/img/start-dark.webp)

## 3. Find your way round

| Where | What |
| --- | --- |
| The middle | The game |
| The left | **Things**: everything in the scene |
| The right | The **Inspector**: the parts of the thing you pick; and the conversation, where you talk to an agent |
| Under the game | The transport and the timeline: every step you played |

[A tour of the window](../../editor/tour.md) names each region.

## 4. Play, pause and go back

1. Press **Play** (`Space`) and click the picture: the keys are the game's now. `Esc`
   gives them back.
2. Press **Pause** (`K`), then **Step** (`L`) and **Step back** (`J`) one step at a time.
3. Drag on the timeline to go back to any moment you played. Press **Play** and the game
   plays along the same run again, exactly as before.

**How you know it worked.** The step number in the transport changes by one with each
step, and the line at its end reads **The run is the test, and it passes**.

## 5. Pick a thing and change it

1. With the game paused, click a thing in the picture, or its row in **Things**.
2. In the Inspector, change its **Position**: type a new value, or drag across it.
3. Press **Undo** (`⌘Z`) to take it back, and **Redo** (`⌘⇧Z`) to put it again.

**How you know it worked.** The game shows the new value at once, and the editor has
written it into the scene's file for you: your game stays a folder of text files.

![A thing picked: its outline and handles in the picture, its row in Things, and its parts and fields in the Inspector](../../editor/img/scene.jpg)

## 6. Ask an agent for a change

> **Note.** Agents need a coding agent's command-line tool, installed and signed in by
> you ([Working with agents](../../editor/agents.md)).

1. Write what should change in **Say what should change** at the right and send it.
2. When the change arrives it is on trial: the game you see runs with it. Press
   **Compare** to see the game before and after side by side on the same input.
3. Read the test's line, then press **Keep** or **Not this one**.

**How you know it worked.** After **Keep**, nothing is on trial and the game is the one
later changes are tried against. After **Not this one**, the files are as they were and
the game runs the old way.

## Where next

- [Play, pause, step and go back](../../editor/play.md): record a play as the game's test.
- [Scene editing](../../editor/scene.md): move, turn, add and delete things by hand.
- [Code](../../editor/code.md): the game's scripts beside the running game.
- [Working with agents](../../editor/agents.md): changes on trial, and several agents at once.
