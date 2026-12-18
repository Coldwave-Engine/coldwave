// Fusion, static fields kept with the world: the C# the generated file is written with,
// added to it as text (`Fusion.Kept.cs` writes the rest). Under .NET it hands out what the
// static fields hold, and takes it back, in the same numbers the trees do (`fusion/kept.rs`).

public sealed partial class Fusion
{
    // What the generated methods are written with: the run of numbers going out and
    // coming in, each object by its number, and .NET's dictionary slot by slot.
    const string Runtime = @"
    internal static partial class Kept
    {
        static readonly System.Runtime.CompilerServices.ConditionalWeakTable<object, object> listed = new();
        /// A read-only list as the `List` Fusion has there: an array just made and turned into
        /// one is a list of its items under Fusion, the same list each time it is asked.
        internal static System.Collections.Generic.List<T>? Listed<T>(System.Collections.Generic.IReadOnlyList<T>? x)
            => x == null ? null : x as System.Collections.Generic.List<T> ?? (System.Collections.Generic.List<T>)listed.GetValue(x, a => new System.Collections.Generic.List<T>((T[])a));
        internal sealed class Sink
        {
            readonly System.Collections.Generic.List<double> numbers = new();
            readonly System.Collections.Generic.Dictionary<object, int> ids = new(System.Collections.Generic.ReferenceEqualityComparer.Instance);
            /// Where each kept field's numbers begin (and, last, where they end), how many objects
            /// were numbered before them, and each list of the library's version as it was walked.
            internal readonly int[] Starts, IdsAt, Versions;
            /// Whether the walk is in a field of the library's (`Coroutine`, `Awaits`), in a frame,
            /// and a check of a step that may not be walked (`Quick`); and what it met: a frame of the
            /// library's holding an object (`Foreign`), a frame in a field of the script's (`Met`).
            internal bool Library, Quick, Foreign, Met;
            internal int Framing;
            // The objects numbered in the fields copied from the last run, which were not walked.
            int skipped;
            readonly System.Collections.Generic.List<double> patches = new();
            internal Sink() : this(0) { }
            internal Sink(int fields) => (Starts, IdsAt, Versions) = (new int[fields + 1], new int[fields + 1], new int[fields + 1]);
            internal void Add(double number) => numbers.Add(number);
            /// Empties it for the next walk; what it has room for stays.
            internal void Clear()
            {
                numbers.Clear();
                ids.Clear();
                (skipped, Library, Quick, Foreign, Met, Framing) = (0, false, false, false, false, 0);
            }
            /// How many objects it has numbered.
            internal int Objects => ids.Count + skipped;
            /// The kept field `field` begins here.
            internal void Part(int field, bool library) => (Starts[field], IdsAt[field], Library) = (numbers.Count, Objects, library);
            /// The version of the library's list in the field `field`, as it is walked.
            internal void Versioned(int field, object? list) => Versions[field] = Version(list);
            /// The numbers of the field `field`, a list of the library's, as the last run has them, when
            /// the list was not changed since: what its walk would give. 0, or why the step is walked.
            internal int Copy(Sink last, int field, object? list)
            {
                int version = Version(list);
                if (version == NoVersion) return Unversioned;
                if (version != last.Versions[field]) return Changed;
                Versions[field] = version;
                System.Collections.Generic.CollectionExtensions.AddRange(numbers, System.Runtime.InteropServices.CollectionsMarshal.AsSpan(last.numbers)[last.Starts[field]..last.Starts[field + 1]]);
                skipped += last.IdsAt[field + 1] - last.IdsAt[field];
                return 0;
            }
            /// After a check, `Quiet` when this run is the last one but for the library's
            /// counters (the fields `counters`), whose new numbers are then written into `last`
            /// and given as a place and a number each by `Patches`; else why the step is walked.
            internal int Same(Sink last, int[] counters, bool[] library)
            {
                if (Met) return Framed;
                numbers[1] = Objects;
                System.Span<double> now = System.Runtime.InteropServices.CollectionsMarshal.AsSpan(numbers), was = System.Runtime.InteropServices.CollectionsMarshal.AsSpan(last.numbers);
                if (now.Length != was.Length || !System.MemoryExtensions.SequenceEqual<int>(Starts, last.Starts)) return User;
                patches.Clear();
                foreach (int field in counters)
                {
                    int at = Starts[field];
                    if (System.BitConverter.DoubleToUInt64Bits(now[at]) == System.BitConverter.DoubleToUInt64Bits(was[at])) continue;
                    patches.Add(at);
                    patches.Add(now[at]);
                    now[at] = was[at];
                }
                System.Span<ulong> these = System.Runtime.InteropServices.MemoryMarshal.Cast<double, ulong>(now), those = System.Runtime.InteropServices.MemoryMarshal.Cast<double, ulong>(was);
                if (!System.MemoryExtensions.SequenceEqual<ulong>(these, those))
                {
                    int at = System.MemoryExtensions.CommonPrefixLength<ulong>(these, those), field = 0;
                    while (field + 1 < Starts.Length - 1 && Starts[field + 1] <= at) field++;
                    return at >= Starts[0] && library[field] ? Changed : User;
                }
                for (int i = 0; i < patches.Count; i += 2) was[(int)patches[i]] = patches[i + 1];
                return Quiet;
            }
            /// The counters that changed, a place in the run and a number each.
            internal System.ReadOnlySpan<double> Patches() => System.Runtime.InteropServices.CollectionsMarshal.AsSpan(patches);
            internal double[] Numbers() => numbers.ToArray();
            internal void Wide(ulong number) { Add((uint)number); Add((uint)(number >> 32)); }
            internal void Text(string? text)
            {
                if (text == null) { Add(0.0); return; }
                Add(text.Length + 1);
                foreach (char unit in text) Add(unit);
            }
            /// A root: its number, new when it was not met, and nothing of what it holds.
            internal void Note(object? held, bool empty)
            {
                if (held == null) { Add(0.0); return; }
                if (empty) { Add(1.0); return; }
                if (!ids.TryGetValue(held, out int id)) ids[held] = id = -(Objects + 1);
                Add(System.Math.Abs(id) + 1);
            }
            /// An object's number. True when what it holds is to follow: the first time.
            internal bool Ref(object? held, bool empty)
            {
                if (held == null) { Add(0.0); return false; }
                if (empty) { Add(1.0); return false; }
                if (!ids.TryGetValue(held, out int id)) id = -(Objects + 1);
                if (id > 0) { Add(id + 1); return false; }
                ids[held] = -id;
                Add(1 - id);
                return true;
            }
            /// The run as it is, for the engine to keep: the numbers whose text `Written` is.
            internal System.ReadOnlySpan<double> Run()
            {
                numbers[1] = Objects;
                return System.Runtime.InteropServices.CollectionsMarshal.AsSpan(numbers);
            }
            internal string Written()
            {
                numbers[1] = Objects;
                var text = new System.Text.StringBuilder(numbers.Count * 3);
                for (int at = 0; at < numbers.Count; at++)
                {
                    double number = numbers[at];
                    if (at > 0) text.Append(' ');
                    if (double.IsNaN(number)) text.Append(""nan"");
                    else if (number == System.Math.Truncate(number) && System.Math.Abs(number) < 9007199254740992.0 && !(number == 0.0 && double.IsNegative(number)))
                        text.Append(((long)number).ToString(System.Globalization.CultureInfo.InvariantCulture));
                    else text.Append('x').Append(System.BitConverter.DoubleToUInt64Bits(number).ToString(""x16"", System.Globalization.CultureInfo.InvariantCulture));
                }
                return text.ToString();
            }
        }

        /// What a step's hand-over was (the third number handed with it, which the engine counts):
        /// not walked; or walked, and why: the first since the world was put back or the code
        /// was loaded, the library's state changed (a frame ran, a list or a number of its
        /// changed), a field of the script's changed, a frame holds an object, the runtime has
        /// no version of a list.
        internal const int Quiet = 1, First = 2, Changed = 3, User = 4, Framed = 5, Unversioned = 6;
        const int NoVersion = int.MinValue;
#if FROST_JIT
        static System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo?> versions = new();
#else
        static readonly System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo?> versions = new();
#endif
        // To see that every step is walked, and the same, where a list has no version.
        static readonly bool unversioned = System.Environment.GetEnvironmentVariable(""FROST_KEPT_UNVERSIONED"") == ""1"";
        static bool told;

        /// How many times a list was changed: .NET's own count of it, a private field it may
        /// not have on every runtime, read only to skip a walk; `NoVersion` when it has none.
        [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.NonPublicFields, typeof(System.Collections.Generic.List<>))]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2075"")]
        static int Version(object? list)
        {
            if (list == null || unversioned) return NoVersion;
            System.Type type = list.GetType();
            if (!versions.TryGetValue(type, out System.Reflection.FieldInfo? field))
            {
                field = type.GetField(""_version"", Own);
                if (field?.FieldType != typeof(int)) field = null;
                versions[type] = field;
                if (field == null && !told)
                {
                    told = true;
                    System.Console.Error.WriteLine(""Coldwave: this .NET's lists keep no count of their changes, so what the static fields hold is walked after every step"");
                }
            }
            return field == null ? NoVersion : (int)field.GetValue(list)!;
        }

        /// Stops the step when two walks of one moment differ: a fault of the engine's, which
        /// the checking mode (`FROST_FUSION_CHECK_KEPT`, every debug build) is there to find.
        internal static void Same(Sink walked, Sink against, string what, string than = ""the reflection walk"")
        {
            System.ReadOnlySpan<double> a = walked.Run(), b = against.Run();
            int n = System.Math.Min(a.Length, b.Length), at = 0;
            while (at < n && System.BitConverter.DoubleToUInt64Bits(a[at]) == System.BitConverter.DoubleToUInt64Bits(b[at])) at++;
            if (at == n && a.Length == b.Length) return;
            string said = at < n ? $""{a[at]} where it gives {b[at]}"" : $""{a.Length} numbers where it gives {b.Length}"";
            throw new System.InvalidOperationException($""FROST_FUSION_CHECK_KEPT: {what} of the static fields is not what {than} gives, at number {at}: {said}; this is a fault of the engine's"");
        }

        internal sealed class Source
        {
            readonly double[] numbers;
            int at;
            /// Each object by its number, and whether what it holds was read.
            internal readonly System.Collections.Generic.List<object?> Made = new() { null };
            readonly System.Collections.Generic.List<bool> read = new() { true };
            internal Source(string text)
            {
                string[] words = text.Split(' ', System.StringSplitOptions.RemoveEmptyEntries);
                numbers = new double[words.Length];
                for (int i = 0; i < words.Length; i++)
                    numbers[i] = words[i] == ""nan"" ? double.NaN
                        : words[i][0] == 'x' ? System.BitConverter.UInt64BitsToDouble(ulong.Parse(words[i].Substring(1), System.Globalization.NumberStyles.HexNumber, System.Globalization.CultureInfo.InvariantCulture))
                        : long.Parse(words[i], System.Globalization.CultureInfo.InvariantCulture);
            }
            /// Whether the run is of these static fields; the roots come next.
            internal bool Is(double mark)
            {
                at = 2;
                return numbers.Length >= 2 && numbers[0] == mark;
            }
            internal double Next() => numbers[at++];
            internal ulong Wide() { ulong low = (uint)Next(); ulong high = (uint)Next(); return high << 32 | low; }
            internal string? Text()
            {
                int length = (int)Next();
                if (length == 0) return null;
                var units = new char[length - 1];
                for (int i = 0; i < units.Length; i++) units[i] = (char)(int)Next();
                return new string(units);
            }
            /// A root: `held` is the object a `readonly` field holds, which stays the one it is.
            internal void Root(object? held)
            {
                int id = (int)Next() - 1;
                if (id < 1) return;
                if (id == Made.Count) { Made.Add(null); read.Add(false); }
                if (held != null) Made[id] = held;
            }
            /// Whether what the object of this number holds comes now: the first time it is met.
            internal bool First(int id)
            {
                if (id == Made.Count) { Made.Add(null); read.Add(true); return true; }
                if (read[id]) return false;
                read[id] = true;
                return true;
            }
        }

        /// A static field the generated code cannot name (a private one, a `readonly`
        /// one), read and written by reflection.
        internal sealed class Static
        {
            readonly System.Reflection.FieldInfo found;
            internal System.Type Type => found.FieldType;

            [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2070"")]
            internal Static([System.Diagnostics.CodeAnalysis.DynamicallyAccessedMembers(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields | System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.NonPublicFields)] System.Type owner, string name)
                => found = owner.GetField(name, Any)!;

            internal object? Value
            {
                get => found.GetValue(null);
                set => found.SetValue(null, value);
            }
        }

        /// One slot of a dictionary or of a set: its key and value (a set's item is its key),
        /// or (`Free` of -1 or more) the slot freed before it.
        internal struct Slot { internal int Free; internal object? Key; internal object? Value; }

        const System.Reflection.BindingFlags Own = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic;
        internal const System.Reflection.BindingFlags Any = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Static
            | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.DeclaredOnly;

        /// .NET's dictionary or set slot by slot, in the order it goes over them, with the
        /// slots its removed keys left and the last one freed: what the order of either
        /// depends on once keys were removed. Read from its own fields, which have no
        /// other door.
        [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.NonPublicFields, typeof(System.Collections.Generic.HashSet<>))]
        [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, ""System.Collections.Generic.HashSet`1.Entry"", ""System.Private.CoreLib"")]
        [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.NonPublicFields, typeof(System.Collections.Generic.Dictionary<,>))]
        [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, ""System.Collections.Generic.Dictionary`2.Entry"", ""System.Private.CoreLib"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2075"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2026"")]
        internal static Slot[] Slots(object held, out int freed)
        {
            System.Type type = held.GetType();
            var keyed = held as System.Collections.IDictionary;
            int free = (int)type.GetField(""_freeCount"", Own)!.GetValue(held)!;
            if (free == 0)
            {
                // No removed key has left a slot: the order is the order added.
                var all = new System.Collections.Generic.List<Slot>();
                if (keyed != null) foreach (System.Collections.DictionaryEntry pair in keyed) all.Add(new Slot { Free = -2, Key = pair.Key, Value = pair.Value });
                else foreach (object? item in (System.Collections.IEnumerable)held) all.Add(new Slot { Free = -2, Key = item });
                freed = -1;
                return all.ToArray();
            }
            int used = (int)type.GetField(""_count"", Own)!.GetValue(held)!;
            freed = (int)type.GetField(""_freeList"", Own)!.GetValue(held)!;
            var entries = (System.Array)type.GetField(""_entries"", Own)!.GetValue(held)!;
            System.Type entry = entries.GetType().GetElementType()!;
            // A set's entry names its fields with capitals, and has no value.
            var (next, key, value) = keyed != null ? (entry.GetField(""next"")!, entry.GetField(""key"")!, entry.GetField(""value""))
                : (entry.GetField(""Next"")!, entry.GetField(""Value"")!, null);
            var slots = new Slot[used];
            for (int i = 0; i < used; i++)
            {
                object one = entries.GetValue(i)!;
                int after = (int)next.GetValue(one)!;
                // A freed slot's `next` is -3 less the slot freed before it.
                slots[i] = after < -1 ? new Slot { Free = -3 - after } : new Slot { Free = -2, Key = key.GetValue(one), Value = value?.GetValue(one) };
            }
            return slots;
        }

        /// Makes an empty dictionary what `slots` say, with what .NET's own `Add` and
        /// `Remove` do: a key in every slot, then those of the freed slots removed in the
        /// order that leaves `freed` the last one freed.
        internal static void Fill(System.Collections.IDictionary held, Slot[] slots, int freed)
        {
            System.Type of = held.GetType().GetGenericArguments()[0], kept = held.GetType().GetGenericArguments()[1];
            var taken = new System.Collections.Generic.HashSet<object>();
            foreach (var slot in slots) if (slot.Free < -1) taken.Add(slot.Key!);
            var stood = new object?[slots.Length];
            long count = 0;
            for (int i = 0; i < slots.Length; i++)
            {
                if (slots[i].Free < -1) { held.Add(slots[i].Key!, slots[i].Value); continue; }
                // A key that is none of the dictionary's, to stand in a freed slot.
                object stand;
                do stand = Stand(of, count++); while (!taken.Add(stand));
                stood[i] = stand;
                held.Add(stand, kept.IsValueType ? System.Activator.CreateInstance(kept) : null);
            }
            // The slots in the order they were freed, last first; removed first to last.
            var order = new System.Collections.Generic.List<int>();
            for (int at = freed; at >= 0 && order.Count <= slots.Length; at = slots[at].Free) order.Add(at);
            for (int i = order.Count - 1; i >= 0; i--) held.Remove(stood[order[i]]!);
        }

        /// The same for a set of whole numbers or of strings.
        internal static void Fill<T>(System.Collections.Generic.HashSet<T> held, Slot[] slots, int freed)
        {
            var taken = new System.Collections.Generic.HashSet<object>();
            foreach (var slot in slots) if (slot.Free < -1) taken.Add(slot.Key!);
            var stood = new T[slots.Length];
            long count = 0;
            for (int i = 0; i < slots.Length; i++)
            {
                if (slots[i].Free < -1) { held.Add((T)slots[i].Key!); continue; }
                object stand;
                do stand = Stand(typeof(T), count++); while (!taken.Add(stand));
                stood[i] = (T)stand;
                held.Add(stood[i]);
            }
            var order = new System.Collections.Generic.List<int>();
            for (int at = freed; at >= 0 && order.Count <= slots.Length; at = slots[at].Free) order.Add(at);
            for (int i = order.Count - 1; i >= 0; i--) held.Remove(stood[order[i]]);
        }

        static object Stand(System.Type of, long count)
        {
            if (of == typeof(int)) return (int)count;
            if (of == typeof(long)) return count;
            if (of == typeof(string)) return ""\0"" + count.ToString(System.Globalization.CultureInfo.InvariantCulture);
            throw new System.InvalidOperationException(""a dictionary kept in a static field has keys of `int`, `long` or `string`"");
        }

        /// The same run of numbers for a value the generated code cannot name or reach:
        /// walked as the script runs, each type by its fields in the order it declares
        /// them (a class's after those of the class above it), as the trees lay them out.
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2070"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2072"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2067"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2062"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""Trimming"", ""IL2075"")]
        [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""AOT"", ""IL3050"")]
        internal static partial class Dyn
        {
#if FROST_JIT
            static System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo[]> fields = new();
#else
            static readonly System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo[]> fields = new();
#endif
            /// Each class that keeps its number, with it (0: an abstract one), both ways.
#if FROST_JIT
            /// A script's own (two scripts' own classes have the same numbers), below.
            static System.Collections.Generic.Dictionary<System.Type, int> kinds = new();
            static System.Collections.Generic.Dictionary<int, System.Type> classes = new();
            // Each script's own, traded with the live tables as a script is entered: its classes'
            // numbers, and every table by type (its types are its own, and a table that held them
            // past its unload would keep its code in memory).
            static Dyn() => ScriptOwn.Others += own =>
            {
                var mine = (Tables)(own.Dyn ??= new Tables());
                (kinds, mine.Kinds) = (mine.Kinds, kinds);
                (classes, mine.Classes) = (mine.Classes, classes);
                (Kept.versions, mine.Versions) = (mine.Versions, Kept.versions);
                (fields, mine.Fields) = (mine.Fields, fields);
                (plans, mine.Plans) = (mine.Plans, plans);
                (lists, mine.Lists) = (mine.Lists, lists);
                (shapes, mine.Shapes) = (mine.Shapes, shapes);
                (bodies, mine.Bodies) = (mine.Bodies, bodies);
            };
            sealed class Tables
            {
                internal System.Collections.Generic.Dictionary<System.Type, int> Kinds = new();
                internal System.Collections.Generic.Dictionary<int, System.Type> Classes = new();
                internal System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo?> Versions = new();
                internal System.Collections.Generic.Dictionary<System.Type, System.Reflection.FieldInfo[]> Fields = new();
                internal System.Collections.Generic.Dictionary<System.Type, Plan> Plans = new();
                internal System.Collections.Generic.HashSet<System.Type> Lists = new();
                internal System.Collections.Generic.Dictionary<System.Type, Shape> Shapes = new();
                internal System.Collections.Generic.Dictionary<System.Type, Part[]> Bodies = new();
            }
#else
            static readonly System.Collections.Generic.Dictionary<System.Type, int> kinds = new();
            static readonly System.Collections.Generic.Dictionary<int, System.Type> classes = new();
#endif
            internal static void Made<[System.Diagnostics.CodeAnalysis.DynamicallyAccessedMembers(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicParameterlessConstructor)] T>() { }
            internal static void Kind(System.Type type, int id)
            {
                kinds[type] = id;
                if (id > 0) classes[id] = type;
            }

            /// A coroutine as the compiler made it: its place, each slot's field (none for a
            /// slot that is never live where it can stand), and which are live at each place.
            sealed class Plan
            {
                internal System.Reflection.FieldInfo State = null!;
                internal System.Reflection.FieldInfo?[] Slots = null!;
                internal System.Type[] Types = null!;
                internal bool[][] Live = null!;
                /// What .NET's state is at a job's first `await` (0), against a coroutine's first `yield` (1).
                internal int From;
                /// The fast walk's reading of the state and of each slot, and each slot's zero (`Fusion.KeptWalk.cs`).
                internal Part? State2;
                internal Part?[]? Parts;
                internal double[]?[]? Zeros;
            }
#if FROST_JIT
            static System.Collections.Generic.Dictionary<System.Type, Plan> plans = new();
#else
            static readonly System.Collections.Generic.Dictionary<System.Type, Plan> plans = new();
#endif

            /// The coroutine `owner.name` (taking `parameters`), numbered `id` among the
            /// script's: its parameters, then each local kept across a `yield` with the local
            /// whose field a Release build may keep it in (`Fusion.Coroutines.cs`), and which
            /// are live at each place it can stand.
            internal static void Coroutine(System.Type owner, string name, string[] parameters, int id, string[] locals, string[] owners, int[][] live, int job)
            {
                // The compiler's class for it, `<name>d__N`, nested in the method's class: found by
                // its name, which a page's trimming keeps, where it may drop a method's
                // attributes and its parameters' names (two coroutines of one name are CW108).
                System.Type? type = null;
                foreach (var nested in owner.GetNestedTypes(Any))
                    if (nested.Name.StartsWith(""<"" + name + "">d__"")) type = nested;
                if (type == null) throw new System.InvalidOperationException($""the engine found no class of .NET's for the coroutine `{name}`: say so to the engine's makers"");
                var all = type.GetFields(Any & ~System.Reflection.BindingFlags.Static);
                System.Reflection.FieldInfo? Named(string field) => System.Array.Find(all, f => f.Name == field);
                System.Reflection.FieldInfo? Hoisted(string local) => System.Array.Find(all, f => f.Name.StartsWith(""<"" + local + "">5__""));
                var plan = new Plan { State = Named(""<>1__state"")!, Slots = new System.Reflection.FieldInfo?[parameters.Length + locals.Length], Types = new System.Type[parameters.Length + locals.Length] };
                for (int i = 0; i < parameters.Length; i++)
                {
                    plan.Slots[i] = Named(parameters[i]);
                    plan.Types[i] = plan.Slots[i]?.FieldType ?? typeof(object);
                }
                for (int i = 0; i < locals.Length; i++)
                {
                    var field = Hoisted(locals[i]) ?? Hoisted(owners[i]);
                    plan.Slots[parameters.Length + i] = field;
                    plan.Types[parameters.Length + i] = field?.FieldType ?? typeof(object);
                }
                plan.Live = new bool[live.Length][];
                for (int at = 0; at < live.Length; at++)
                {
                    plan.Live[at] = new bool[plan.Slots.Length];
                    foreach (int slot in live[at])
                    {
                        if (plan.Slots[slot] == null) throw new System.InvalidOperationException($""the engine found no field of .NET's coroutine `{name}` for its slot {slot}: say so to the engine's makers"");
                        plan.Live[at][slot] = true;
                    }
                }
                plan.From = job == 0 ? 0 : 1;
                plans[type] = plan;
                Kind(type, id);
            }

            static object? Zero(System.Type type) => type.IsValueType ? System.Activator.CreateInstance(type) : null;

            // A coroutine: where it stands, then each slot, live or zero.
            static void Routine(Sink s, object value, Plan plan)
            {
                int state = (int)plan.State.GetValue(value)! + plan.From;
                s.Add(state);
                bool[]? live = state >= 0 && state < plan.Live.Length ? plan.Live[state] : null;
                for (int i = 0; i < plan.Slots.Length; i++)
                    Reflected(s, live != null && live[i] ? plan.Slots[i]!.GetValue(value) : Zero(plan.Types[i]), plan.Types[i]);
            }

            static void Routine(Source s, object made, Plan plan)
            {
                int state = (int)s.Next();
                plan.State.SetValue(made, state - plan.From);
                bool[]? live = state >= 0 && state < plan.Live.Length ? plan.Live[state] : null;
                for (int i = 0; i < plan.Slots.Length; i++)
                {
                    object? one = Back(s, plan.Types[i]);
                    if (live != null && live[i]) plan.Slots[i]!.SetValue(made, one);
                }
            }

            // A tuple's fields, which compiled ahead of time keep what reflection reads only
            // when named here (the script's own types are roots of the trimming: `ship.rs`).
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,,,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,,,,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,,,,,>))]
            [System.Diagnostics.CodeAnalysis.DynamicDependency(System.Diagnostics.CodeAnalysis.DynamicallyAccessedMemberTypes.PublicFields, typeof(System.ValueTuple<,,,,,,,>))]
            static System.Reflection.FieldInfo[] Of(System.Type type)
            {
                if (fields.TryGetValue(type, out var known)) return known;
                var all = new System.Collections.Generic.List<System.Reflection.FieldInfo>();
                if (!type.IsValueType && type.BaseType is System.Type above && above != typeof(object)) all.AddRange(Of(above));
                var own = type.GetFields(Any & ~System.Reflection.BindingFlags.Static);
                // Compiled ahead of time a field has no token, and reflection gives them in
                // the order of the metadata, which is the order declared.
                if (System.Array.TrueForAll(own, System.Reflection.MemberInfoExtensions.HasMetadataToken))
                    System.Array.Sort(own, (a, b) => a.MetadataToken.CompareTo(b.MetadataToken));
                // The engine table's count of its changes is not kept (`Counts`).
                all.AddRange(type == typeof(FusedTable) ? System.Array.FindAll(own, field => field.Name != ""Version"") : own);
                return fields[type] = all.ToArray();
            }

            static bool Number(System.Type type, out System.Type under)
            {
                under = type.IsEnum ? System.Enum.GetUnderlyingType(type) : type;
                return under.IsPrimitive;
            }

            static bool Is(System.Type type, System.Type generic) => type.IsGenericType && type.GetGenericTypeDefinition() == generic;
            // Whether an object held as this type has the number of its class before its fields.
            static bool Numbered(System.Type type) => type.IsInterface || kinds.ContainsKey(type);

            // A data file's table is kept as the engine's own of the same values (`Table.Fused`).
#if FROST_JIT
            static System.Collections.Generic.HashSet<System.Type> lists = new();
#else
            static readonly System.Collections.Generic.HashSet<System.Type> lists = new();
#endif
            /// A read-only list type Fusion has as a list; any other it has as an array.
            internal static void Listed(System.Type type) => lists.Add(type);

            // A read-only list or dictionary is kept as what Fusion has behind it (`Fusion.ReadOnly.cs`):
            // an array as an array, or, where Fusion has a list, a list of its items (an array the
            // same list each time, as `Listed` makes it); a dictionary as a dictionary. A private or
            // `readonly` static field of one is kept here, by its declared type.
            static bool Shown(ref object? value, ref System.Type type)
            {
                if (!type.IsInterface || !type.IsGenericType) return false;
                System.Type open = type.GetGenericTypeDefinition();
                System.Type[] of = type.GetGenericArguments();
                if (open == typeof(System.Collections.Generic.IReadOnlyDictionary<,>))
                {
                    type = typeof(System.Collections.Generic.Dictionary<,>).MakeGenericType(of);
                    return true;
                }
                if (open != typeof(System.Collections.Generic.IReadOnlyList<>)) return false;
                if (!lists.Contains(type))
                {
                    type = of[0].MakeArrayType();
                    return true;
                }
                System.Type list = typeof(System.Collections.Generic.List<>).MakeGenericType(of);
                if (value is System.Array) value = listed.GetValue(value, a => System.Activator.CreateInstance(list, a)!);
                type = list;
                return true;
            }

            static bool Tabled(ref object? value, ref System.Type type)
            {
                if (type != typeof(Table)) return false;
                (value, type) = (Table.Fused((Table?)value), typeof(FusedTable));
                return true;
            }

            /// The reflection walk, as it was: what the checking mode holds the fast walk to.
            internal static void Reflected(Sink s, object? value, System.Type type)
            {
                Tabled(ref value, ref type);
                Shown(ref value, ref type);
                if (Number(type, out System.Type under))
                {
                    if (under == typeof(bool)) s.Add((bool)value! ? 1.0 : 0.0);
                    else if (under == typeof(char)) s.Add((char)value!);
                    else if (under == typeof(long)) s.Wide((ulong)System.Convert.ToInt64(value));
                    else if (under == typeof(ulong)) s.Wide(System.Convert.ToUInt64(value));
                    else s.Add(System.Convert.ToDouble(value));
                    return;
                }
                if (type == typeof(string)) { s.Text((string?)value); return; }
                if (System.Nullable.GetUnderlyingType(type) is System.Type inner)
                {
                    s.Add(value != null ? 1.0 : 0.0);
                    if (value != null) Reflected(s, value, inner);
                    return;
                }
                if (type.IsValueType)
                {
                    foreach (var field in Of(type)) Reflected(s, field.GetValue(value), field.FieldType);
                    return;
                }
                if (!s.Ref(value, value is System.Array { Rank: 1, Length: 0 })) return;
                // An array of two ranks as Fusion's `FusedGrid`: its rows, its columns, and
                // its items, an array of their own, row by row.
                if (value is System.Array { Rank: 2 } grid)
                {
                    s.Add(grid.GetLength(0));
                    s.Add(grid.GetLength(1));
                    if (!s.Ref(new object(), grid.Length == 0)) return;
                    s.Add(grid.Length);
                    for (int i = 0; i < grid.GetLength(0); i++)
                        for (int j = 0; j < grid.GetLength(1); j++) Reflected(s, grid.GetValue(i, j), type.GetElementType()!);
                }
                else if (value is System.Array array)
                {
                    s.Add(array.Length);
                    for (int i = 0; i < array.Length; i++) Reflected(s, array.GetValue(i), type.GetElementType()!);
                }
                else if (Is(type, typeof(System.Collections.Generic.List<>)))
                {
                    var list = (System.Collections.IList)value!;
                    s.Add(list.Count);
                    for (int i = 0; i < list.Count; i++) Reflected(s, list[i], type.GetGenericArguments()[0]);
                }
                else if (Is(type, typeof(System.Collections.Generic.Dictionary<,>)))
                {
                    var slots = Slots((System.Collections.IDictionary)value!, out int freed);
                    s.Add(slots.Length);
                    s.Add(freed + 1);
                    foreach (var slot in slots)
                    {
                        if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }
                        s.Add(1.0);
                        Reflected(s, slot.Key, type.GetGenericArguments()[0]);
                        Reflected(s, slot.Value, type.GetGenericArguments()[1]);
                    }
                }
                else if (Is(type, typeof(System.Collections.Generic.HashSet<>)))
                {
                    var slots = Slots(value!, out int freed);
                    s.Add(slots.Length);
                    s.Add(freed + 1);
                    foreach (var slot in slots)
                    {
                        if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }
                        s.Add(1.0);
                        Reflected(s, slot.Key, type.GetGenericArguments()[0]);
                    }
                }
                else
                {
                    System.Type real = value!.GetType();
                    if (Numbered(type)) s.Add(kinds[real]);
                    if (plans.TryGetValue(real, out Plan? coroutine)) { Routine(s, value, coroutine); return; }
                    foreach (var field in Of(real)) Reflected(s, field.GetValue(value), field.FieldType);
                }
            }

            internal static object? Back(Source s, System.Type type)
            {
                if (type == typeof(Table)) return Table.Of((FusedTable?)Back(s, typeof(FusedTable)));
                object? none = null;
                if (Shown(ref none, ref type)) return Back(s, type);
                if (Number(type, out System.Type under))
                {
                    object number = under == typeof(bool) ? s.Next() != 0.0 : under == typeof(char) ? (char)(int)s.Next()
                        : under == typeof(long) ? (long)s.Wide() : under == typeof(ulong) ? s.Wide()
                        : System.Convert.ChangeType(s.Next(), under, System.Globalization.CultureInfo.InvariantCulture);
                    return type.IsEnum ? System.Enum.ToObject(type, number) : number;
                }
                if (type == typeof(string)) return s.Text();
                if (System.Nullable.GetUnderlyingType(type) is System.Type inner) return s.Next() == 0.0 ? null : Back(s, inner);
                if (type.IsValueType)
                {
                    object box = System.Activator.CreateInstance(type)!;
                    foreach (var field in Of(type)) field.SetValue(box, Back(s, field.FieldType));
                    return box;
                }
                int r = (int)s.Next();
                if (r == 0) return null;
                if (type.IsArray && type.GetArrayRank() == 1 && r == 1) return System.Array.CreateInstance(type.GetElementType()!, 0);
                if (!s.First(r - 1)) return s.Made[r - 1];
                object? x = s.Made[r - 1];
                if (type.IsArray && type.GetArrayRank() == 2)
                {
                    int rows = (int)s.Next(), columns = (int)s.Next();
                    var grid = x as System.Array;
                    if (grid == null || grid.GetLength(0) != rows || grid.GetLength(1) != columns) grid = System.Array.CreateInstance(type.GetElementType()!, rows, columns);
                    s.Made[r - 1] = grid;
                    int items = (int)s.Next();
                    if (items <= 1 || !s.First(items - 1)) return grid;
                    s.Made[items - 1] = grid;
                    int n = (int)s.Next();
                    for (int k = 0; k < n; k++) grid.SetValue(Back(s, type.GetElementType()!), k / columns, k % columns);
                    return grid;
                }
                if (type.IsArray)
                {
                    int n = (int)s.Next();
                    var array = x as System.Array;
                    if (array == null || array.Length != n) array = System.Array.CreateInstance(type.GetElementType()!, n);
                    s.Made[r - 1] = array;
                    for (int i = 0; i < n; i++) array.SetValue(Back(s, type.GetElementType()!), i);
                    return array;
                }
                if (Is(type, typeof(System.Collections.Generic.List<>)))
                {
                    var list = (System.Collections.IList)(x ?? System.Activator.CreateInstance(type)!);
                    list.Clear();
                    s.Made[r - 1] = list;
                    int n = (int)s.Next();
                    for (int i = 0; i < n; i++) list.Add(Back(s, type.GetGenericArguments()[0]));
                    return list;
                }
                if (Is(type, typeof(System.Collections.Generic.Dictionary<,>)))
                {
                    var held = (System.Collections.IDictionary)(x ?? System.Activator.CreateInstance(type)!);
                    held.Clear();
                    s.Made[r - 1] = held;
                    int used = (int)s.Next(), freed = (int)s.Next() - 1;
                    var slots = new Slot[used];
                    for (int i = 0; i < used; i++)
                    {
                        if (s.Next() == 0.0) { slots[i].Free = (int)s.Next() - 1; continue; }
                        slots[i].Free = -2;
                        slots[i].Key = Back(s, type.GetGenericArguments()[0]);
                        slots[i].Value = Back(s, type.GetGenericArguments()[1]);
                    }
                    Fill(held, slots, freed);
                    return held;
                }
                if (Is(type, typeof(System.Collections.Generic.HashSet<>)))
                {
                    // Of `int`, `long` or `string`: the walk refuses a static field that could hold another.
                    object held = x ?? (type == typeof(System.Collections.Generic.HashSet<int>) ? new System.Collections.Generic.HashSet<int>() : type == typeof(System.Collections.Generic.HashSet<long>) ? new System.Collections.Generic.HashSet<long>() : new System.Collections.Generic.HashSet<string?>());
                    s.Made[r - 1] = held;
                    int used = (int)s.Next(), freed = (int)s.Next() - 1;
                    var slots = new Slot[used];
                    for (int i = 0; i < used; i++)
                    {
                        if (s.Next() == 0.0) { slots[i].Free = (int)s.Next() - 1; continue; }
                        slots[i].Free = -2;
                        slots[i].Key = Back(s, type.GetGenericArguments()[0]);
                    }
                    if (held is System.Collections.Generic.HashSet<int> ints) { ints.Clear(); Fill(ints, slots, freed); }
                    else if (held is System.Collections.Generic.HashSet<long> longs) { longs.Clear(); Fill(longs, slots, freed); }
                    else { var texts = (System.Collections.Generic.HashSet<string?>)held; texts.Clear(); Fill(texts, slots, freed); }
                    return held;
                }
                System.Type real = Numbered(type) ? classes[(int)s.Next()] : type;
                if (x == null || x.GetType() != real) x = System.Runtime.CompilerServices.RuntimeHelpers.GetUninitializedObject(real);
                s.Made[r - 1] = x;
                if (plans.TryGetValue(real, out Plan? resumed)) { Routine(s, x, resumed); return x; }
                foreach (var field in Of(real)) field.SetValue(x, Back(s, field.FieldType));
                return x;
            }

            /// The roots of a value: each array, list or object it is or has in a struct of its own.
            internal static void Note(Sink s, object? value, System.Type type)
            {
                if (Number(type, out _) || type == typeof(string) || System.Nullable.GetUnderlyingType(type) != null) return;
                Tabled(ref value, ref type);
                Shown(ref value, ref type);
                if (!type.IsValueType) s.Note(value, value is System.Array { Rank: 1, Length: 0 });
                else foreach (var field in Of(type)) Note(s, field.GetValue(value), field.FieldType);
            }

            internal static void Root(Source s, object? value, System.Type type, bool stays)
            {
                if (Number(type, out _) || type == typeof(string) || System.Nullable.GetUnderlyingType(type) != null) return;
                Tabled(ref value, ref type);
                Shown(ref value, ref type);
                if (!type.IsValueType) s.Root(stays ? value : null);
                else foreach (var field in Of(type)) Root(s, field.GetValue(value), field.FieldType, stays);
            }
        }
    }
";
}
