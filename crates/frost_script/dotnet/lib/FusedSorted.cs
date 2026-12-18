// `SortedSet<string>` made with `StringComparer.Ordinal`, as Fusion has it: what a
// `[FusionCompile]` step's sorted set of strings is once Fusion compiles it (`Fusion.Data.cs`
// turns each use of .NET's into a use of this one), as `FusedSet` is its set. Under .NET a
// script's sorted set is .NET's own and this class is never used.
//
// It is gone over in ordinal order, a string that is null first. `Add` stops a `foreach`
// going over it whether or not the item was there already, as .NET's does (its version is
// counted up before it looks).
//
// Nothing here stops the step: where .NET throws (a set that is null, an item added while
// a `foreach` goes over it), the walk stops on the script's own line.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// Strings, each once, in ordinal order.
    [FusionCompile]
    public sealed class FusedSorted
    {
        string[] items;
        /// How many items it holds.
        public int Count;
        /// What a `foreach` over it compares: changed by every `Add`.
        public int Version;

        public FusedSorted()
        {
            items = new string[4];
        }

        // Where an item is, or the complement of where it would go.
        int Find(string item)
        {
            int low = 0, high = Count - 1;
            while (low <= high)
            {
                int middle = low + (high - low) / 2;
                int order = string.CompareOrdinal(items[middle], item);
                if (order == 0) return middle;
                if (order < 0) low = middle + 1;
                else high = middle - 1;
            }
            return ~low;
        }

        /// Adds an item: false when it was there already.
        public bool Add(string item)
        {
            Version++;
            int at = Find(item);
            if (at >= 0) return false;
            at = ~at;
            if (Count == items.Length)
            {
                string[] more = new string[Count * 2];
                for (int copy = 0; copy < Count; copy++) more[copy] = items[copy];
                items = more;
            }
            for (int move = Count; move > at; move--) items[move] = items[move - 1];
            items[at] = item;
            Count++;
            return true;
        }

        /// Whether it holds an item.
        public bool Contains(string item) => Find(item) >= 0;

        /// The item at a place in the order, for `foreach`.
        public string ItemAt(int at) => items[at];
    }
}
