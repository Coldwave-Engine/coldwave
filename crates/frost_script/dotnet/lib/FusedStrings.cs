// `HashSet<string>` as Fusion has it: what a `[FusionCompile]` step's set of strings is
// once Fusion compiles it (`Fusion.Library.cs` turns each use of .NET's into a use of this
// one), as `FusedSet` is its set of whole numbers. Under .NET a script's set is .NET's own
// and this class is never used.
//
// It is `FusedSet` with strings for items: the same slots, so the same order, which
// depends only on what was added and removed and never on an item's hash (.NET's hash of
// a string is another on every run). A string that is null is an item like any other, as
// in .NET's: its hash is 0, and it is the same as itself alone. Two strings are the same
// when their code units are, which is how .NET's set compares with no comparer given.
//
// Nothing here stops the step: where .NET throws (a set that is null, a capacity below
// zero, an item added while a `foreach` goes over it), the walk stops on the script's own line.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System;

    /// Strings, each once, in .NET's order.
    [FusionCompile]
    public sealed class FusedStrings
    {
        // The first slot of each bucket, counted from one (0: none).
        int[]? buckets;
        // Each slot's hash, the next slot of its bucket (-1: the last) and its item.
        // A free slot's `next` is -3 less the next free slot, as .NET writes it.
        int[]? hashes;
        int[]? nexts;
        string?[]? items;
        // The slots ever used, the last one freed (-1: none) and how many are free.
        int used;
        int freeList = -1;
        int freeCount;
        /// What a `foreach` over it compares: changed only when an item is added.
        public int Version;

        public FusedStrings() { }

        public FusedStrings(int capacity)
        {
            if (capacity > 0) Initialize(capacity);
        }

        /// How many items it holds.
        public int Count => used - freeCount;

        void Initialize(int capacity)
        {
            int size = Prime(capacity);
            buckets = new int[size];
            hashes = new int[size];
            nexts = new int[size];
            items = new string?[size];
            freeList = -1;
        }

        // The least prime at least `least`, and at least 3: how many slots there are. The
        // number of slots changes where an item's bucket is, never the order.
        static int Prime(int least)
        {
            int at = least < 3 ? 3 : least | 1;
            while (true)
            {
                bool prime = true;
                for (int divisor = 3; divisor * divisor <= at; divisor += 2)
                    if (at % divisor == 0)
                    {
                        prime = false;
                        break;
                    }
                if (prime) return at;
                at += 2;
            }
        }

        int Bucket(int hash) => (int)((uint)hash % (uint)buckets!.Length);

        // A string's hash: of its code units; of none, 0.
        static int Hash(string? item)
        {
            if (item == null) return 0;
            int hash = 0;
            for (int at = 0; at < item.Length; at++) hash = hash * 31 + item[at];
            return hash;
        }

        /// Whether `item` is in it.
        public bool Contains(string? item)
        {
            if (buckets == null) return false;
            int hash = Hash(item);
            int at = buckets[Bucket(hash)] - 1;
            while (at >= 0)
            {
                if (hashes![at] == hash && string.Equals(items![at], item)) return true;
                at = nexts![at];
            }
            return false;
        }

        /// The item in a slot `Next` gave.
        public string? ItemAt(int slot) => items![slot];

        /// Puts `item` in, and gives whether it was not there already.
        public bool Add(string? item)
        {
            if (buckets == null) Initialize(0);
            int hash = Hash(item);
            int bucket = Bucket(hash);
            int at = buckets![bucket] - 1;
            while (at >= 0)
            {
                if (hashes![at] == hash && string.Equals(items![at], item)) return false;
                at = nexts![at];
            }
            int slot;
            if (freeCount > 0)
            {
                slot = freeList;
                freeList = -3 - nexts![freeList];
                freeCount--;
            }
            else
            {
                if (used == hashes!.Length)
                {
                    Resize();
                    bucket = Bucket(hash);
                }
                slot = used;
                used++;
            }
            hashes![slot] = hash;
            nexts![slot] = buckets![bucket] - 1;
            items![slot] = item;
            buckets[bucket] = slot + 1;
            Version++;
            return true;
        }

        // Twice as many slots, each item in the slot it had, the buckets made again.
        void Resize()
        {
            int size = Prime(2 * used);
            int[] moreHashes = new int[size], moreNexts = new int[size];
            string?[] moreItems = new string?[size];
            Array.Copy(hashes!, moreHashes, used);
            Array.Copy(nexts!, moreNexts, used);
            Array.Copy(items!, moreItems, used);
            hashes = moreHashes;
            nexts = moreNexts;
            items = moreItems;
            buckets = new int[size];
            for (int slot = 0; slot < used; slot++)
            {
                if (moreNexts[slot] < -1) continue;
                int bucket = Bucket(moreHashes[slot]);
                moreNexts[slot] = buckets[bucket] - 1;
                buckets[bucket] = slot + 1;
            }
        }

        /// Takes `item` out, and gives whether it was there. Its slot is the next one a new item takes.
        public bool Remove(string? item)
        {
            if (buckets == null) return false;
            int hash = Hash(item);
            int bucket = Bucket(hash);
            int last = -1;
            int at = buckets[bucket] - 1;
            while (at >= 0)
            {
                if (hashes![at] == hash && string.Equals(items![at], item))
                {
                    if (last < 0) buckets[bucket] = nexts![at] + 1;
                    else nexts![last] = nexts![at];
                    nexts![at] = -3 - freeList;
                    freeList = at;
                    freeCount++;
                    return true;
                }
                last = at;
                at = nexts![at];
            }
            return false;
        }

        /// Takes every item out.
        public void Clear()
        {
            if (used == 0) return;
            Array.Clear(buckets!);
            Array.Clear(hashes!, 0, used);
            Array.Clear(nexts!, 0, used);
            Array.Clear(items!, 0, used);
            used = 0;
            freeList = -1;
            freeCount = 0;
        }

        /// The first slot from `slot` on that holds an item, or -1: what a `foreach` goes over, in order.
        public int Next(int slot)
        {
            while ((uint)slot < (uint)used)
            {
                if (nexts![slot] >= -1) return slot;
                slot++;
            }
            return -1;
        }
    }
}
