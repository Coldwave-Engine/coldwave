# Assets

**Assets** shows the game's files as what they are: a picture as a picture, a sheet as its
frames, a sound as its wave. There is no import step. It reads the game's folder, so a
file an agent adds is there as soon as it exists.

![Assets open in the dock: the folders and kinds at the left, every file drawn as what it is, and the picked file in the Inspector with what uses it](img/assets.jpg)

## Look at a file

1. Press **Assets** in the dock (or the **Assets** tab of the left column).
2. Press a file. The Inspector shows what it is, what uses it, its path and size, and
   whether the export copies it.
3. Double-press it to open it: a picture, sheet, sound, font or model opens in the viewer;
   a scene opens in the game; a script opens in Code.

**How you know it worked.** **Used by** lists every thing, clip and script that names the
file, each a press away, or says **Not used**. The viewer takes the game's place and `Esc`
closes it; looking never changes a file.

## Bring files in

1. Drop files anywhere on the window. Or press **Bring a file in** and choose them.
2. That is all: pictures, sounds and fonts are copied into the game's folder, each where
   its kind lives.

**How you know it worked.** The dock says what came in and where it was copied (for a
sheet, how many frames it found), and the first file is picked. **Undo** takes the files
out again. A file already in the game is left as it is.

## Turn a picture into a thing

1. Drag a picture from **Assets** onto the game.
2. Let go where it should be.

**How you know it worked.** A sprite of the picture is there, picked, with a row in
**Things**. It is one step of undo.

## Rename or remove a file

1. Open the file's menu and choose **Rename…**, **Where it is named** or **Remove from
   the game**.
2. Read the card before anything happens. A rename lists each place the engine would
   write the new name into, and each place it would leave for you, and why.
3. Confirm.

**How you know it worked.** After a rename the game loads again from its files and starts
at step 0 with no new problems. A file that something still names is not removed: the card
says where. Both can be undone.

## See an animation's clips

1. Choose the **Animation** layout in the title bar.
2. Pick a clip in the list.

**How you know it worked.** The clip's frames are outlined on its sheet, and the Inspector
shows its frame size, count, speed and whether it loops.
[Animation](../guide/guides/animation.md) explains clips.

## Where a file came from

**Assets › Sources** lists every file with where it came from, its licence when one is
known and what uses it, and shows the credits an export will carry.

## Making files

**Coming next.** **Assets › Make** is where the editor will ask a service to make a
picture, a sheet or a sound for the thing you picked. In today's builds no service is
connected, and nothing is made or spent.
