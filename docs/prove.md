# Change it while it runs, then prove it

```sh
frost dev game.toml                     # edit a script while it plays
frost prove                            # read the verdict and the run's ending
frost prove --says Transform.y,Ball.dx  # hold the intended differences
frost land                             # accept the run and pictures, then commit
```

`frost prove [GAME.toml|FOLDER]` is a client of `change.prove`. With no path it checks
every recorded project at the top of the current folder. A file selects one recording.
The baseline is the last accepted run when available, otherwise HEAD; the answer names
it. `--against REV` or `--against accepted` selects explicitly. An accepted binary asset is kept only by hash; if it changed, use a git baseline with
the old bytes. A game with neither needs
a known run kept by `frost test --write`, or a commit, first.

The run's ending, differing parts and their first steps, known writer locations and
changed shots precede the final verdict on stdout. Plain `next:` hints go to stderr;
JSON keeps them as data. Answers stay within 4 KB by paging whole unexpected parts,
including writers. Follow `next` (`--after N`) with the compared files unchanged until
no parts remain; review every page before accepting. A whole record with context too
large to fit is refused: narrow the comparison. Fields are grouped by entity and
component; a writer is the first differing field's known location.

A shot that changed is kept as evidence in the proof's own folder, `.frost/prove/shots/` (`NAME.new.png`,
the frame now, and `NAME.diff.png`, what changed), never among the game's files, so it never goes with a
copy, a landing or a commit; a shot as it was leaves nothing there.

`frost review` (`--copy NAME` for a copy) walks those pending `.new.png` pictures of the game's named shots. Each
entry prints the diff and pending image paths. Open those paths in an image viewer,
then enter `accept`, `reject`, or `skip` (the default, also on end of input). Only accept
writes anything: it validates the pending PNG, copies those exact bytes over the kept
picture, then removes the pending file. Reject and skip leave the evidence for another
review. The command never redraws a picture. Exit 1 means pictures remain unaccepted.

`frost land [GAME.toml]` runs the existing `test --write --accept-shots` and commits the
game folder with a `frost land:` message. `--says PART,...` first gates the change and
names those parts in the commit. It needs a repository with HEAD and a git identity.
A game with shots needs a graphics adapter; landing refuses before acceptance if one
is absent. The commit excludes `.frost` and leaves staged files outside the game alone.
If acceptance or commit fails, it reports the error; inspect the working tree before
retrying. `frost land --undo` reverts HEAD only when it is a frost landing and the
working tree is clean.

`frost land --copy NAME` calls `copy.land`, which uses the existing copy proof and
landing journal. It does not create a git commit. The same form is selected when run
inside `.frost/copies/NAME`. Copy undo remains the protocol's `project.undo {landing}`.
