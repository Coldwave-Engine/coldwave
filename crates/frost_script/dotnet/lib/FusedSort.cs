// Licensed to the .NET Foundation under one or more agreements.
// The .NET Foundation licenses this file to you under the MIT license.
//
// .NET's sort, as Fusion has it: what `List<T>.Sort` and `Array.Sort` are once Fusion
// compiles a step (`Fusion.Library.cs` turns each use of .NET's into a use of these). Under
// .NET a script's sort is .NET's own and nothing here is used.
//
// Adapted for Coldwave from .NET's runtime (https://github.com/dotnet/runtime,
// src/libraries/System.Private.CoreLib/src/System/Collections/Generic/ArraySortHelper.cs,
// Copyright (c) .NET Foundation and Contributors, MIT; the licence's text is
// `crates/frost_script/dotnet-random/LICENSE.TXT`). A sort that is not stable leaves equal
// items in an order that is the algorithm's own, so the algorithm is .NET's, comparison for
// comparison and swap for swap: an introspective sort, which is a quicksort with the median
// of three as its pivot, an insertion sort for 16 items and fewer, and a heapsort once it
// is deeper than twice the logarithm of the length. What was changed: references into the
// span are indexes, `++left` inside a condition is written out before it, the tests of an
// item for null are gone (`FusedOrder` sorts values only), and where .NET's walk towards
// the pivot leaves the span (a comparison that does not hold its own order: .NET throws)
// the sort gives back that it did.
//
// Nothing here stops the step: where .NET throws (a list or an array that is null, a range
// outside the array, a comparison that walked off the end), the walk stops on the script's
// own line before or after the call.
//
// `FusedSort` is the sort by a comparison (.NET's `ArraySortHelper<T>`): each of its
// methods is written once for each comparison it is called with, which is a method known
// as the script is compiled. `FusedOrder<T>` is the sort by the items' own `CompareTo`
// (.NET's `GenericArraySortHelper<T>`, which is another algorithm in its pivot's walk), and
// `FusedFloats<T>` moves what is not a number to the front first, as .NET does for a
// `float` and a `double`.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System;
    using System.Collections.Generic;
    using System.Runtime.InteropServices;

    /// .NET's sort by a comparison.
    [FusionCompile]
    public static class FusedSort
    {
        /// `Array.Sort(array, comparison)`. What each sort by a comparison gives is whether
        /// the comparison held its own order as far as the sort needs it to stay in the span.
        public static bool OfArray<T>(T[] array, Comparison<T> comparer) => Sort(array.AsSpan(), comparer);

        /// `list.Sort(comparison)`.
        public static bool OfList<T>(List<T> list, Comparison<T> comparer)
        {
            if (!Sort(CollectionsMarshal.AsSpan(list), comparer)) return false;
            FusedList<T>.Changed(list);
            return true;
        }

        /// Twice the whole part of the logarithm of the length, and two: how deep the quicksort goes.
        public static int Depth<T>(Span<T> keys)
        {
            int log = 0;
            for (int length = keys.Length; length > 1; length >>= 1) log++;
            return 2 * (log + 1);
        }

        public static bool Sort<T>(Span<T> keys, Comparison<T> comparer) => keys.Length <= 1 || IntroSort(keys, Depth(keys), comparer);

        static void SwapIfGreater<T>(Span<T> keys, Comparison<T> comparer, int i, int j)
        {
            if (comparer(keys[i], keys[j]) > 0)
            {
                T key = keys[i];
                keys[i] = keys[j];
                keys[j] = key;
            }
        }

        static void Swap<T>(Span<T> a, int i, int j)
        {
            T t = a[i];
            a[i] = a[j];
            a[j] = t;
        }

        static bool IntroSort<T>(Span<T> keys, int depthLimit, Comparison<T> comparer)
        {
            int partitionSize = keys.Length;
            while (partitionSize > 1)
            {
                if (partitionSize <= 16)
                {
                    if (partitionSize == 2)
                    {
                        SwapIfGreater(keys, comparer, 0, 1);
                        return true;
                    }
                    if (partitionSize == 3)
                    {
                        SwapIfGreater(keys, comparer, 0, 1);
                        SwapIfGreater(keys, comparer, 0, 2);
                        SwapIfGreater(keys, comparer, 1, 2);
                        return true;
                    }
                    InsertionSort(keys.Slice(0, partitionSize), comparer);
                    return true;
                }
                if (depthLimit == 0)
                {
                    HeapSort(keys.Slice(0, partitionSize), comparer);
                    return true;
                }
                depthLimit--;
                int p = PickPivotAndPartition(keys.Slice(0, partitionSize), comparer);
                if (p < 0) return false;
                // The pivot is where it belongs: what is after it is sorted here, what is before it next.
                if (!IntroSort(keys.Slice(p + 1, partitionSize - (p + 1)), depthLimit, comparer)) return false;
                partitionSize = p;
            }
            return true;
        }

        // Where the pivot went, or -1 when the walk towards it left the span.
        static int PickPivotAndPartition<T>(Span<T> keys, Comparison<T> comparer)
        {
            int hi = keys.Length - 1;
            // The median of three, and the three sorted, since they were compared.
            int middle = hi >> 1;
            SwapIfGreater(keys, comparer, 0, middle);
            SwapIfGreater(keys, comparer, 0, hi);
            SwapIfGreater(keys, comparer, middle, hi);
            T pivot = keys[middle];
            Swap(keys, middle, hi - 1);
            int left = 0, right = hi - 1;
            while (left < right)
            {
                left++;
                while (true)
                {
                    if (left > hi) return -1;
                    if (!(comparer(keys[left], pivot) < 0)) break;
                    left++;
                }
                right--;
                while (true)
                {
                    if (right < 0) return -1;
                    if (!(comparer(pivot, keys[right]) < 0)) break;
                    right--;
                }
                if (left >= right) break;
                Swap(keys, left, right);
            }
            if (left != hi - 1) Swap(keys, left, hi - 1);
            return left;
        }

        static void HeapSort<T>(Span<T> keys, Comparison<T> comparer)
        {
            int n = keys.Length;
            for (int i = n >> 1; i >= 1; i--) DownHeap(keys, i, n, comparer);
            for (int i = n; i > 1; i--)
            {
                Swap(keys, 0, i - 1);
                DownHeap(keys, 1, i - 1, comparer);
            }
        }

        static void DownHeap<T>(Span<T> keys, int i, int n, Comparison<T> comparer)
        {
            T d = keys[i - 1];
            while (i <= n >> 1)
            {
                int child = 2 * i;
                if (child < n && comparer(keys[child - 1], keys[child]) < 0) child++;
                if (!(comparer(d, keys[child - 1]) < 0)) break;
                keys[i - 1] = keys[child - 1];
                i = child;
            }
            keys[i - 1] = d;
        }

        static void InsertionSort<T>(Span<T> keys, Comparison<T> comparer)
        {
            for (int i = 0; i < keys.Length - 1; i++)
            {
                T t = keys[i + 1];
                int j = i;
                while (j >= 0 && comparer(t, keys[j]) < 0)
                {
                    keys[j + 1] = keys[j];
                    j--;
                }
                keys[j + 1] = t;
            }
        }
    }

    /// .NET's sort and search by the items' own `CompareTo`, of values.
    [FusionCompile]
    public static class FusedOrder<T> where T : IComparable<T>
    {
        /// `Array.Sort(array)`.
        public static void OfArray(T[] array) => Sort(array.AsSpan());

        /// `Array.Sort(array, index, length)`.
        public static void OfArray(T[] array, int index, int length) => Sort(array.AsSpan(index, length));

        /// `list.Sort()`.
        public static void OfList(List<T> list)
        {
            if (list.Count > 1) Sort(CollectionsMarshal.AsSpan(list));
            FusedList<T>.Changed(list);
        }

        /// `list.BinarySearch(item)`: where it is, or the complement of where it would go.
        public static int Search(List<T> list, T value) => Search(CollectionsMarshal.AsSpan(list), value);

        /// `Array.BinarySearch(array, value)`.
        public static int Search(T[] array, T value) => Search(array.AsSpan(), value);

        public static int Search(Span<T> keys, T value)
        {
            int lo = 0;
            int hi = keys.Length - 1;
            while (lo <= hi)
            {
                int i = lo + ((hi - lo) >> 1);
                int order = keys[i].CompareTo(value);
                if (order == 0) return i;
                if (order < 0) lo = i + 1;
                else hi = i - 1;
            }
            return ~lo;
        }

        public static void Sort(Span<T> keys)
        {
            if (keys.Length > 1) IntroSort(keys, FusedSort.Depth(keys));
        }

        static void SwapIfGreater(Span<T> keys, int i, int j)
        {
            if (keys[i].CompareTo(keys[j]) > 0) Swap(keys, i, j);
        }

        static void Swap(Span<T> keys, int i, int j)
        {
            T t = keys[i];
            keys[i] = keys[j];
            keys[j] = t;
        }

        static void IntroSort(Span<T> keys, int depthLimit)
        {
            int partitionSize = keys.Length;
            while (partitionSize > 1)
            {
                if (partitionSize <= 16)
                {
                    if (partitionSize == 2)
                    {
                        SwapIfGreater(keys, 0, 1);
                        return;
                    }
                    if (partitionSize == 3)
                    {
                        SwapIfGreater(keys, 0, 1);
                        SwapIfGreater(keys, 0, 2);
                        SwapIfGreater(keys, 1, 2);
                        return;
                    }
                    InsertionSort(keys.Slice(0, partitionSize));
                    return;
                }
                if (depthLimit == 0)
                {
                    HeapSort(keys.Slice(0, partitionSize));
                    return;
                }
                depthLimit--;
                int p = PickPivotAndPartition(keys.Slice(0, partitionSize));
                IntroSort(keys.Slice(p + 1, partitionSize - (p + 1)), depthLimit);
                partitionSize = p;
            }
        }

        static int PickPivotAndPartition(Span<T> keys)
        {
            int last = keys.Length - 1, middle = (keys.Length - 1) >> 1, nextToLast = keys.Length - 2;
            SwapIfGreater(keys, 0, middle);
            SwapIfGreater(keys, 0, last);
            SwapIfGreater(keys, middle, last);
            // The middle one is the pivot, put just before the last.
            T pivot = keys[middle];
            Swap(keys, middle, nextToLast);
            // Left and right walk towards each other, swapping, until they cross: neither
            // leaves the span, whatever the items' `CompareTo` says.
            int left = 0, right = nextToLast;
            while (left < right)
            {
                while (left < nextToLast)
                {
                    left++;
                    if (!(pivot.CompareTo(keys[left]) > 0)) break;
                }
                while (right > 0)
                {
                    right--;
                    if (!(pivot.CompareTo(keys[right]) < 0)) break;
                }
                if (left >= right) break;
                Swap(keys, left, right);
            }
            if (left != nextToLast) Swap(keys, left, nextToLast);
            return left;
        }

        static void HeapSort(Span<T> keys)
        {
            int n = keys.Length;
            for (int i = n >> 1; i >= 1; i--) DownHeap(keys, i, n);
            for (int i = n; i > 1; i--)
            {
                Swap(keys, 0, i - 1);
                DownHeap(keys, 1, i - 1);
            }
        }

        static void DownHeap(Span<T> keys, int i, int n)
        {
            T d = keys[i - 1];
            while (i <= n >> 1)
            {
                int child = 2 * i;
                if (child < n && keys[child - 1].CompareTo(keys[child]) < 0) child++;
                if (!(d.CompareTo(keys[child - 1]) < 0)) break;
                keys[i - 1] = keys[child - 1];
                i = child;
            }
            keys[i - 1] = d;
        }

        static void InsertionSort(Span<T> keys)
        {
            for (int i = 0; i < keys.Length - 1; i++)
            {
                T t = keys[i + 1];
                int j = i;
                while (j >= 0 && t.CompareTo(keys[j]) < 0)
                {
                    keys[j + 1] = keys[j];
                    j--;
                }
                keys[j + 1] = t;
            }
        }
    }

    /// .NET's sort of a `float` and a `double`: what is not a number goes to the front, in
    /// the order .NET leaves it there, and the rest is sorted by `<`.
    [FusionCompile]
    public static class FusedFloats<T> where T : IComparable<T>, System.Numerics.INumberBase<T>
    {
        /// `Array.Sort(array)`.
        public static void OfArray(T[] array) => Sort(array.AsSpan());

        /// `Array.Sort(array, index, length)`.
        public static void OfArray(T[] array, int index, int length) => Sort(array.AsSpan(index, length));

        /// `list.Sort()`.
        public static void OfList(List<T> list)
        {
            if (list.Count > 1) Sort(CollectionsMarshal.AsSpan(list));
            FusedList<T>.Changed(list);
        }

        public static void Sort(Span<T> keys)
        {
            if (keys.Length <= 1) return;
            int left = 0;
            for (int i = 0; i < keys.Length; i++)
            {
                if (T.IsNaN(keys[i]))
                {
                    T temp = keys[left];
                    keys[left] = keys[i];
                    keys[i] = temp;
                    left++;
                }
            }
            if (left == keys.Length) return;
            FusedOrder<T>.Sort(keys.Slice(left));
        }
    }
}
