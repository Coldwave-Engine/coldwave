// `Dictionary<TKey, TValue>` as Fusion has it, for keys that are `int`, `long` or `string`:
// what a `[FusionCompile]` step's dictionary is once Fusion compiles it (`Fusion.Dictionary.cs`
// turns each use of .NET's into a use of this one). Under .NET a script's dictionary is
// .NET's own and this class is never used.
//
// It keeps .NET's order: a dictionary is gone over in the order of the slots its entries are
// in. A new key takes the slot the last removed key left, else the next one never used;
// growing keeps every entry in its slot. That order depends only on what was added and
// removed, never on a key's hash, so Fusion's hash of a string need not be .NET's (which is
// another on every run). Adding a key that was not there is the only change that stops a
// `foreach` going over it (.NET's version): giving a key a new value, removing one and
// clearing do not.
//
// Nothing here stops the step: where .NET throws (a missing key, a key added twice, a key
// that is null), the walk stops on the script's own line before or after the call.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System;
    using System.Collections.Generic;

    /// One slot: its key's hash, the next slot of its bucket (-1: the last; a free slot's
    /// is -3 less the next free slot, as .NET writes it), its key and its value, together,
    /// as .NET's dictionary keeps an entry: a turn of a bucket's chain reads one array.
    public struct FusedEntry<TKey, TValue>
    {
        public int Hash;
        public int Next;
        public TKey Key;
        public TValue Value;
    }

    /// Keys and their values, in .NET's order.
    [FusionCompile]
    public sealed class FusedDictionary<TKey, TValue> where TKey : IEquatable<TKey>
    {
        // How many slots there are: as many buckets as entries. It is the first field, and
        // written only right before both arrays are made again (`Initialize`, `Resize`):
        // where a dictionary never leaves its method, Fusion then knows each array is as
        // long as this says, through every loop (`emit/sized.rs`).
        int size;
        // The first entry of each bucket, counted from one (0: none).
        int[]? buckets;
        FusedEntry<TKey, TValue>[]? entries;
        // The slots ever used, the last one freed (-1: none) and how many are free.
        int used;
        int freeList = -1;
        int freeCount;
        /// What a `foreach` over it compares: changed only when a key is added.
        public int Version;

        public FusedDictionary() { }

        public FusedDictionary(int capacity)
        {
            if (capacity > 0) Initialize(capacity);
        }

        /// How many keys it holds.
        public int Count => used - freeCount;

        void Initialize(int capacity)
        {
            size = Prime(capacity);
            buckets = new int[size];
            entries = new FusedEntry<TKey, TValue>[size];
            freeList = -1;
        }

        // The least prime at least `least`, and at least 3: how many slots there are. The
        // number of slots changes where an entry's bucket is, never the order.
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

        int Hash(TKey key) => key.GetHashCode();

        int Bucket(int hash) => (int)((uint)hash % (uint)buckets!.Length);

        /// The slot of `key`, or -1 when it is not there. A chain ends at a slot that is not
        /// one (-1, as an unsigned number past every slot): the walk's test is the index's
        /// own compare, as .NET writes it.
        public int Find(TKey key)
        {
            int[]? heads = buckets;
            if (heads == null) return -1;
            int hash = Hash(key);
            FusedEntry<TKey, TValue>[] slots = entries!;
            int bucket = (int)((uint)hash % (uint)heads.Length);
            int at = heads[bucket] - 1;
            while ((uint)at < (uint)slots.Length)
            {
                ref FusedEntry<TKey, TValue> slot = ref slots[at];
                if (slot.Hash == hash && slot.Key.Equals(key)) return at;
                at = slot.Next;
            }
            return -1;
        }

        /// The key in a slot `Find` or `Next` gave.
        public TKey KeyAt(int slot) => entries![slot].Key;

        /// The value in a slot `Find` or `Next` gave.
        public TValue ValueAt(int slot) => entries![slot].Value;

        /// Puts `value` under `key`. When the key is there already, `overwrite` says whether
        /// its value becomes this one; what it gives is whether the dictionary took the value.
        public bool Insert(TKey key, TValue value, bool overwrite)
        {
            if (buckets == null) Initialize(0);
            int hash = Hash(key);
            int[] heads = buckets!;
            FusedEntry<TKey, TValue>[] slots = entries!;
            int bucket = (int)((uint)hash % (uint)heads.Length);
            int at = heads[bucket] - 1;
            while ((uint)at < (uint)slots.Length)
            {
                ref FusedEntry<TKey, TValue> found = ref slots[at];
                if (found.Hash == hash && found.Key.Equals(key))
                {
                    if (overwrite) found.Value = value;
                    return overwrite;
                }
                at = found.Next;
            }
            int index;
            if (freeCount > 0)
            {
                index = freeList;
                freeList = -3 - slots[freeList].Next;
                freeCount--;
            }
            else
            {
                if (used == slots.Length)
                {
                    Resize();
                    heads = buckets!;
                    slots = entries!;
                    bucket = (int)((uint)hash % (uint)heads.Length);
                }
                index = used;
                used++;
            }
            ref FusedEntry<TKey, TValue> slot = ref slots[index];
            slot.Hash = hash;
            slot.Next = heads[bucket] - 1;
            slot.Key = key;
            slot.Value = value;
            heads[bucket] = index + 1;
            Version++;
            return true;
        }

        // Twice as many slots, each entry in the slot it had, the buckets made again.
        void Resize()
        {
            FusedEntry<TKey, TValue>[] old = entries!;
            size = Prime(2 * used);
            buckets = new int[size];
            entries = new FusedEntry<TKey, TValue>[size];
            int[] heads = buckets;
            FusedEntry<TKey, TValue>[] more = entries;
            Array.Copy(old, more, used);
            for (int index = 0; index < used; index++)
            {
                ref FusedEntry<TKey, TValue> slot = ref more[index];
                if (slot.Next < -1) continue;
                int bucket = (int)((uint)slot.Hash % (uint)heads.Length);
                slot.Next = heads[bucket] - 1;
                heads[bucket] = index + 1;
            }
        }

        /// Takes `key` out, and gives whether it was there. Its slot is the next one a new key takes.
        public bool Remove(TKey key)
        {
            if (buckets == null) return false;
            int hash = Hash(key);
            int bucket = Bucket(hash);
            FusedEntry<TKey, TValue>[] slots = entries!;
            int last = -1;
            int at = buckets[bucket] - 1;
            while ((uint)at < (uint)slots.Length)
            {
                ref FusedEntry<TKey, TValue> slot = ref slots[at];
                if (slot.Hash == hash && slot.Key.Equals(key))
                {
                    if (last < 0) buckets[bucket] = slot.Next + 1;
                    else slots[last].Next = slot.Next;
                    slot.Next = -3 - freeList;
                    freeList = at;
                    freeCount++;
                    return true;
                }
                last = at;
                at = slot.Next;
            }
            return false;
        }

        /// Takes every key out.
        public void Clear()
        {
            if (used == 0) return;
            Array.Clear(buckets!);
            Array.Clear(entries!, 0, used);
            used = 0;
            freeList = -1;
            freeCount = 0;
        }

        /// The first slot from `slot` on that holds a key, or -1: what a `foreach` goes over, in order.
        public int Next(int slot)
        {
            while ((uint)slot < (uint)used)
            {
                if (entries![slot].Next >= -1) return slot;
                slot++;
            }
            return -1;
        }
    }

    /// `new List<TKey>(d.Keys)` and `new List<TValue>(d.Values)`: each in the order a
    /// `foreach` goes over them. A class of its own, made only for a game that asks.
    [FusionCompile]
    public static class FusedKeys<TKey, TValue> where TKey : IEquatable<TKey>
    {
        public static List<TKey> Keys(FusedDictionary<TKey, TValue> d)
        {
            var list = new List<TKey>(d.Count);
            for (int slot = d.Next(0); slot >= 0; slot = d.Next(slot + 1)) list.Add(d.KeyAt(slot));
            return list;
        }

        public static List<TValue> Values(FusedDictionary<TKey, TValue> d)
        {
            var list = new List<TValue>(d.Count);
            for (int slot = d.Next(0); slot >= 0; slot = d.Next(slot + 1)) list.Add(d.ValueAt(slot));
            return list;
        }
    }
}
