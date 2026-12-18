// What `List<T>` and `Array` do beyond what Fusion's trees have of their own (`Add`,
// `Clear`, `RemoveAt`, an element, `Array.Copy`, `Array.Clear`), as Fusion has it: written
// in the C# Fusion compiles, each as .NET does it, so that a list is left as .NET leaves it
// and a `foreach` over one is stopped by what stops it under .NET (`Fusion.Library.cs`
// turns each use of .NET's into a use of these). Under .NET a script's list is .NET's own
// and nothing here is used.
//
// Nothing here stops the step: where .NET throws (a list or an array that is null, an
// index or a range outside it), the walk stops on the script's own line before the call.
//
// `FusedList<T>` is what needs nothing of the items. `FusedFind` is what asks a method of
// each item (`RemoveAll`, `FindIndex`, `Find`, `Exists`): each of its methods is written
// once for each method it is called with, which is one known as the script is compiled.
// `FusedSame<T>` is what compares items as .NET's `EqualityComparer<T>.Default` does.
// `FusedGrid<T>` is an array of two ranks (`T[,]`): its items row by row in one array, as
// .NET lays them out, with how many rows and columns it has.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System;
    using System.Collections.Generic;
    using System.Runtime.InteropServices;

    /// What a list and an array do that asks nothing of their items.
    [FusionCompile]
    public static class FusedList<T>
    {
        /// One more change to a list, which a `foreach` over it is stopped by: an element
        /// given itself is one, as it is under .NET. A list with nothing in it has no
        /// `foreach` under way that has not been stopped already by what emptied it.
        public static void Changed(List<T> list)
        {
            if (list.Count > 0) list[0] = list[0];
        }

        /// `list.Insert(index, item)`.
        public static void Insert(List<T> list, int index, T item)
        {
            int count = list.Count;
            list.Add(item);
            Span<T> all = CollectionsMarshal.AsSpan(list);
            for (int at = count; at > index; at--) all[at] = all[at - 1];
            all[index] = item;
        }

        /// `list.RemoveRange(index, count)`.
        public static void RemoveRange(List<T> list, int index, int count)
        {
            int size = list.Count;
            if (count == 0) return;
            Span<T> all = CollectionsMarshal.AsSpan(list);
            for (int at = index; at < size - count; at++) all[at] = all[at + count];
            for (int gone = 0; gone < count; gone++) list.RemoveAt(list.Count - 1);
        }

        /// `list.AddRange(other)` of a list: as many as it has when asked, so a list may be added to itself.
        public static void AddRange(List<T> list, List<T> more)
        {
            int count = more.Count;
            for (int at = 0; at < count; at++) list.Add(more[at]);
        }

        /// `list.AddRange(array)`.
        public static void AddRange(List<T> list, T[] more)
        {
            for (int at = 0; at < more.Length; at++) list.Add(more[at]);
        }

        /// `list.ToArray()`.
        public static T[] ToArray(List<T> list)
        {
            Span<T> all = CollectionsMarshal.AsSpan(list);
            T[] made = new T[all.Length];
            for (int at = 0; at < all.Length; at++) made[at] = all[at];
            return made;
        }

        /// `list.Reverse()`.
        public static void Reverse(List<T> list)
        {
            if (list.Count > 1) Reverse(CollectionsMarshal.AsSpan(list));
            Changed(list);
        }

        /// `Array.Reverse(array)`.
        public static void Reverse(T[] array) => Reverse(array.AsSpan());

        /// `Array.Reverse(array, index, length)`.
        public static void Reverse(T[] array, int index, int length) => Reverse(array.AsSpan(index, length));

        public static void Reverse(Span<T> all)
        {
            for (int low = 0, high = all.Length - 1; low < high; low++, high--)
            {
                T held = all[low];
                all[low] = all[high];
                all[high] = held;
            }
        }

        /// `Array.Fill(array, value)`.
        public static void Fill(T[] array, T value)
        {
            for (int at = 0; at < array.Length; at++) array[at] = value;
        }

        /// `Array.Fill(array, value, start, count)`.
        public static void Fill(T[] array, T value, int start, int count)
        {
            for (int at = start; at < start + count; at++) array[at] = value;
        }
    }

    /// What a list does that asks a method of each item.
    [FusionCompile]
    public static class FusedFind
    {
        /// `list.FindIndex(match)`: the first place whose item it says yes to, or -1.
        public static int FindIndex<T>(List<T> list, Predicate<T> match)
        {
            int count = list.Count;
            for (int at = 0; at < count; at++)
                if (match(list[at])) return at;
            return -1;
        }

        /// `list.Exists(match)`.
        public static bool Exists<T>(List<T> list, Predicate<T> match) => FindIndex(list, match) != -1;

        /// `list.Find(match)`: the first item it says yes to, or the type's nothing.
        public static T? Find<T>(List<T> list, Predicate<T> match)
        {
            int count = list.Count;
            // What is at the place once the method has said yes: it may have given the
            // place another item, and .NET reads the place again.
            for (int at = 0; at < count; at++)
                if (match(list[at])) return list[at];
            return default;
        }

        /// `list.FindAll(match)`: a new list of the items it says yes to, in their order.
        /// As .NET's, the item is read again from its place once the method has said yes.
        public static List<T> FindAll<T>(List<T> list, Predicate<T> match)
        {
            var found = new List<T>();
            for (int at = 0; at < list.Count; at++)
                if (match(list[at])) found.Add(list[at]);
            return found;
        }

        /// `list.RemoveAll(match)`: each item asked once, in order; those kept moved down
        /// in their order; how many went. An item is moved in the list's array with no
        /// change said to the list, as .NET moves it: the one change is said at the end, so
        /// a method that throws part way leaves a `foreach` over the list going, as under .NET.
        public static int RemoveAll<T>(List<T> list, Predicate<T> match)
        {
            int size = list.Count, free = 0;
            while (free < size && !match(list[free])) free++;
            if (free >= size) return 0;
            int current = free + 1;
            Span<T> all = CollectionsMarshal.AsSpan(list);
            while (current < size)
            {
                while (current < size && match(all[current])) current++;
                if (current < size)
                {
                    all[free] = all[current];
                    free++;
                    current++;
                }
            }
            int gone = size - free;
            for (int at = 0; at < gone; at++) list.RemoveAt(list.Count - 1);
            return gone;
        }

        /// `list.FindLastIndex(match)`: the last place whose item it says yes to, or -1,
        /// asked from the end of what the list had when it was called.
        public static int FindLastIndex<T>(List<T> list, Predicate<T> match)
        {
            for (int at = list.Count - 1; at >= 0; at--)
                if (match(list[at])) return at;
            return -1;
        }
    }

    /// What a list does that compares its items, as .NET's own comparer of the type does.
    [FusionCompile]
    public static class FusedSame<T> where T : IEquatable<T>
    {
        /// `list.LastIndexOf(item)`: the last place it is at, or -1.
        public static int LastIndexOf(List<T> list, T item)
        {
            for (int at = list.Count - 1; at >= 0; at--)
                if (list[at].Equals(item)) return at;
            return -1;
        }
    }

    /// `T[,]`: `Rows` rows of `Columns` items, row by row in `Items`. `a[i, j]` is
    /// `a.Items[a.At(i, j)]`, which the walk writes out where it is (`Fusion.Grid.cs`).
    [FusionCompile]
    public sealed class FusedGrid<T>
    {
        /// How many rows: `GetLength(0)`.
        public readonly int Rows;
        /// How many items in a row: `GetLength(1)`.
        public readonly int Columns;
        /// Every item, row by row.
        public readonly T[] Items;

        /// `new T[rows, columns]`, once the walk has found neither below zero.
        public FusedGrid(int rows, int columns)
        {
            Rows = rows;
            Columns = columns;
            Items = new T[rows * columns];
        }

        /// Where `[row, column]` is in `Items`; -1, which is outside it, for a row or a
        /// column outside the array, so that the step stops on the element as .NET throws.
        public int At(int row, int column) => (uint)row < (uint)Rows && (uint)column < (uint)Columns ? row * Columns + column : -1;
    }
}
