# A tour of the window

With a game open, the window is one surface: the game in the middle and everything else
round it. This page names each region, so the other pages can say "the dock" or "the
Inspector" and mean one place.

![The editor's window with its regions numbered: 1 the title bar, 2 the left column, 3 the game, 4 the tools, 5 the Inspector, 6 the conversation, 7 the transport, 8 the timeline, 9 the dock's line](img/tour.jpg)

| | Region | What you do there |
| --- | --- | --- |
| 1 | Title bar | Switch between **Game** and **Code**, search, **Undo**, **Redo**, choose **Desktop** or **Web**, **Export** |
| 2 | Left column | See who is on the game (**Party**), its **Things**, **Layers** and **Assets**; **+** adds |
| 3 | The game | Play it, or pick things in it while it is paused |
| 4 | Tools | Choose what a press on the picture does; the eye chooses what is drawn over it |
| 5 | Inspector | Read and change the picked thing. With nothing picked, the game itself |
| 6 | Conversation | Tell an agent what should change |
| 7 | Transport | Play, pause, step, loop, speed; the game's test; **Record this run** |
| 8 | Timeline | Go back to any moment of the run |
| 9 | Dock | **Output**, **Problems**, **Tests**, **Profiler**, **Saves**, **State**, **Assets** |

## Try each region once

1. Press **Play** in the transport (7), then click the game (3): the keys are the game's.
2. Press `Esc`, then pause. Click a thing in the game: it is outlined, its row lights up
   in **Things** (2) and its values fill the Inspector (5).
3. Drag on the timeline (8): the game goes back.
4. Press **Code** in the title bar (1): the game's files take the middle and the live game
   moves to the right column. **Game** brings the picture back.
5. Press `⌘K` (`Ctrl+K`) and type a thing's name: the search field finds things, lines of
   scripts and scenes, assets and the editor's actions.
6. Press **Problems** in the dock (9): what the engine finds wrong in the game's files,
   each with its file and line.

**How you know it worked.** Every region answered in place and the game never restarted.
The dock's line still names the engine and what the last step drew.

## Good to know

- **Two more dock tabs** appear when they have something to show: **Landing**, when agents
  have copies of the game, and **Stopped**, when a script is held at a line.
- **Layouts.** Beside the views the title bar offers **Game**, **Debug** (a script held at
  a line) and **Animation** (an animation's clips) when they apply.
- **A narrow window.** Under 1040 points wide, the Inspector and the conversation share
  one pane with a switch between them.
- **`C`** over the game shows and hides the right column. A button at the far right of the
  title bar leaves only the conversation in the window.
- **The editor underneath** is a general code editor: tabs, find and replace, a terminal,
  git. Tools that have nothing to do with a game are left out of the window; one switch in
  **Settings › Engine** brings them back.
