# Tables read from data files

`loads.cs` is one marked C# script shaped like a game's loaders: `Rows.Of(file)` asks the
engine for a data file (`Data.Get`), puts the names of its tables in order in a
`SortedSet<string>` and gives a `Row` for each; `Market.Load` reads every row into a
`StallDef` (texts, numbers, a truth, a list of texts and one of numbers) and keeps them
in static fields: a list, a dictionary by name, a motto and three numbers, and with them
the rows as they were read (which hold the file's table between them) and a table of the
market's own file, both asked again in every later step. It loads at its first step and
again every 90 steps; every 37 steps it loads `data/broken.toml`, whose second table has
its price in words, catches the `DataError` the row throws, counts what was read before
it, keeps that for the one step and loads the market again in the next; every 53 steps
it finds `data/empty.toml` to have no table. Each step it writes what it read into the
stalls' columns and into the text fields of the scene.

`data/stalls.toml` has what a reader of numbers and text gets wrong first: a keeper named
with letters outside ASCII and with a pair of surrogates, a quotation mark in a text, an
empty text in a list, a list that is empty and one left out, a price of -0, of
0.016666666666666666, of 0.30000000000000004, the largest `double`, the smallest, 1e-7 and
6.02214076e23, and a file longer than the room a call is first given for its answer.

Under .NET the table is the library's own `Table`. Under Fusion the same loader is
compiled (docs/fusion-native.md, "Data tables"): the table is the engine's own C# over
the same call, and what is kept is in the module's persistent heap. The static fields
are in the world under both routes, so the checksum covers every table that was read.

`checksums.txt` holds the whole world's checksum after each step from 0 to 240, measured
under .NET 11 on macOS arm64. `frost_remote`'s `session::fusion` holds Fusion to them as
the machine code `frost export` makes, every byte of the world equal to .NET's after each
step, and again for 45 steps from a snapshot of step 40 put back and from a seek back to
step 20. `replay` in `game.toml` is `frost test`'s. The tests never rewrite either.
