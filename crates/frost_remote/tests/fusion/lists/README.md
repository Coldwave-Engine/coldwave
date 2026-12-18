# Lists kept in the `[State]` struct

`lists.cs` is one marked C# script whose `[State]` struct keeps a list of each of the five
kinds of number (`bool`, `int`, `uint`, `float`, `double`) beside a struct of numbers and a
`uint`. Under .NET the host makes each list again before every step and every `OnScene`
from what the world keeps, and hands it back after; under Fusion the trees of
`frost_script`'s `fusion/lists.rs` do the same through the same call, `KeptList`
(docs/fusion-native.md, "Lists in the kept struct"). The lists grow past what one call
carries each way, shrink, are emptied and made anew, and hold a not-a-number, both zeros
and the ends of `int` and `uint`. The two must leave the same world after every step.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps. It has no
recorded run of its own, so it is here and not in `fixtures/csharp/`.
