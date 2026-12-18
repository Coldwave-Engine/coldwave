// Fusion, static fields kept with the world: the walk of what the generated code cannot
// name (`Kept.Dyn`), made fast. What the reflection walk (`Fusion.KeptRuntime.cs`, `Reflected`)
// asks of each value's type every time (what it is, what it holds, which of its fields are
// live) is asked once per type and kept as a `Shape`; a field is read by a getter made once
// for it where .NET compiles code as it runs (the desktop's `frost dev`, `run`, `serve` and
// the editor), and by its `FieldInfo` where it does not (an export compiled ahead of time, a
// web page). Both give the numbers the reflection walk gives, in its order, which the
// checking mode holds them to every step (`Fusion.Kept.cs`, `Keep`).

public sealed partial class Fusion
{
    const string Walker = @"
    internal static partial class Kept
    {
        internal static partial class Dyn
        {
            /// Whether the walk is the reflection walk, as the checking mode asks.
            internal static bool Reference;

            const int Numeric = 0, Truth = 1, Unit = 2, Long = 3, Unsigned = 4, Words = 5, Maybe = 6, Struct = 7,
                Grid = 8, Array = 9, List = 10, Keyed = 11, Set = 12, Object = 13;

            /// What a value held as one type is, asked once: its kind, what it holds, and how
            /// it is seen first (a data file's table as the engine's, a read-only list as a list).
            sealed class Shape
            {
                internal int Kind;
                internal System.TypeCode Code;
                internal System.Type Type = null!;
                internal Shape? Of, Valued;
                internal Part[] Parts = null!;
                internal bool Tabled, Numbered;
                internal System.Type? Listing;
                /// The class of the last object held so, with its number and how it is walked:
                /// a list's objects are mostly of one class.
                internal System.Type? Real;
                internal int Number;
                internal Plan? Plan;
                internal Part[]? Body;
            }

            /// A field of a struct, an object or a frame, and how it is read.
            sealed class Part
            {
                internal System.Reflection.FieldInfo Field = null!;
                internal Shape Shape = null!;
                internal System.Func<object, double>? Number;
                internal System.Func<object, ulong>? Wide;
                internal System.Func<object, object?>? Get;
            }

#if FROST_JIT
            static System.Collections.Generic.Dictionary<System.Type, Shape> shapes = new();
#else
            static readonly System.Collections.Generic.Dictionary<System.Type, Shape> shapes = new();
#endif
#if FROST_JIT
            static System.Collections.Generic.Dictionary<System.Type, Part[]> bodies = new();
#else
            static readonly System.Collections.Generic.Dictionary<System.Type, Part[]> bodies = new();
#endif
            static readonly bool compiled = System.Runtime.CompilerServices.RuntimeFeature.IsDynamicCodeCompiled;

            static Shape ShapeOf(System.Type declared)
            {
                if (shapes.TryGetValue(declared, out Shape? known)) return known;
                var shape = new Shape();
                // Before what it holds, which may hold it again.
                shapes[declared] = shape;
                System.Type type = declared;
                object? none = null;
                shape.Tabled = Tabled(ref none, ref type);
                if (Shown(ref none, ref type) && lists.Contains(declared)) shape.Listing = type;
                shape.Type = type;
                if (Number(type, out System.Type under))
                {
                    shape.Kind = under == typeof(bool) ? Truth : under == typeof(char) ? Unit : under == typeof(long) ? Long : under == typeof(ulong) ? Unsigned : Numeric;
                    shape.Code = System.Type.GetTypeCode(under);
                }
                else if (type == typeof(string)) shape.Kind = Words;
                else if (System.Nullable.GetUnderlyingType(type) is System.Type inner) { shape.Kind = Maybe; shape.Of = ShapeOf(inner); }
                else if (type.IsValueType) { shape.Kind = Struct; shape.Parts = PartsOf(type); }
                else if (type.IsArray) { shape.Kind = type.GetArrayRank() == 2 ? Grid : Array; shape.Of = ShapeOf(type.GetElementType()!); }
                else if (Is(type, typeof(System.Collections.Generic.List<>))) { shape.Kind = List; shape.Of = ShapeOf(type.GetGenericArguments()[0]); }
                else if (Is(type, typeof(System.Collections.Generic.Dictionary<,>))) { shape.Kind = Keyed; shape.Of = ShapeOf(type.GetGenericArguments()[0]); shape.Valued = ShapeOf(type.GetGenericArguments()[1]); }
                else if (Is(type, typeof(System.Collections.Generic.HashSet<>))) { shape.Kind = Set; shape.Of = ShapeOf(type.GetGenericArguments()[0]); }
                else { shape.Kind = Object; shape.Numbered = Numbered(type); }
                return shape;
            }

            /// The fields of a struct or an object of this class, in the order the reflection walk takes them.
            static Part[] PartsOf(System.Type type)
            {
                if (bodies.TryGetValue(type, out Part[]? known)) return known;
                var fields = Of(type);
                var parts = new Part[fields.Length];
                bodies[type] = parts;
                for (int i = 0; i < fields.Length; i++) parts[i] = PartOf(fields[i]);
                return parts;
            }

            static Part PartOf(System.Reflection.FieldInfo field)
            {
                var part = new Part { Field = field, Shape = ShapeOf(field.FieldType) };
                if (compiled) Getters(part);
                return part;
            }

            /// A getter for the field, compiled once: a number as the walk adds it, else the value.
            [System.Diagnostics.CodeAnalysis.UnconditionalSuppressMessage(""AOT"", ""IL3050"")]
            static void Getters(Part part)
            {
                try
                {
                    System.Reflection.FieldInfo field = part.Field;
                    Shape shape = part.Shape;
                    bool plain = !shape.Tabled && shape.Listing == null;
                    System.Type ret = plain && shape.Kind is Numeric or Truth or Unit ? typeof(double)
                        : plain && shape.Kind is Long or Unsigned ? typeof(ulong) : typeof(object);
                    if (ret == typeof(double) && !(shape.Code is System.TypeCode.Int32 or System.TypeCode.Single or System.TypeCode.Double or System.TypeCode.Boolean
                        or System.TypeCode.Char or System.TypeCode.Byte or System.TypeCode.SByte or System.TypeCode.Int16 or System.TypeCode.UInt16 or System.TypeCode.UInt32)) ret = typeof(object);
                    var method = new System.Reflection.Emit.DynamicMethod(""kept"", ret, new[] { typeof(object) }, typeof(Dyn).Module, true);
                    var il = method.GetILGenerator();
                    il.Emit(System.Reflection.Emit.OpCodes.Ldarg_0);
                    System.Type holder = field.DeclaringType!;
                    il.Emit(holder.IsValueType ? System.Reflection.Emit.OpCodes.Unbox : System.Reflection.Emit.OpCodes.Castclass, holder);
                    il.Emit(System.Reflection.Emit.OpCodes.Ldfld, field);
                    if (ret == typeof(double))
                    {
                        switch (shape.Code)
                        {
                            case System.TypeCode.Boolean:
                                il.Emit(System.Reflection.Emit.OpCodes.Ldc_I4_0);
                                il.Emit(System.Reflection.Emit.OpCodes.Cgt_Un);
                                il.Emit(System.Reflection.Emit.OpCodes.Conv_R8);
                                break;
                            case System.TypeCode.Char or System.TypeCode.Byte or System.TypeCode.UInt16 or System.TypeCode.UInt32:
                                il.Emit(System.Reflection.Emit.OpCodes.Conv_R_Un);
                                il.Emit(System.Reflection.Emit.OpCodes.Conv_R8);
                                break;
                            case System.TypeCode.Double: break;
                            default: il.Emit(System.Reflection.Emit.OpCodes.Conv_R8); break;
                        }
                    }
                    else if (ret == typeof(object) && field.FieldType.IsValueType) il.Emit(System.Reflection.Emit.OpCodes.Box, field.FieldType);
                    il.Emit(System.Reflection.Emit.OpCodes.Ret);
                    if (ret == typeof(double)) part.Number = (System.Func<object, double>)method.CreateDelegate(typeof(System.Func<object, double>));
                    else if (ret == typeof(ulong)) part.Wide = (System.Func<object, ulong>)method.CreateDelegate(typeof(System.Func<object, ulong>));
                    else part.Get = (System.Func<object, object?>)method.CreateDelegate(typeof(System.Func<object, object?>));
                }
                catch (System.Exception)
                {
                    // Read by its `FieldInfo`, as where no code is compiled as the game runs.
                    (part.Number, part.Wide, part.Get) = (null, null, null);
                }
            }

            static void Read(Sink s, object holder, Part part)
            {
                if (part.Number != null) s.Add(part.Number(holder));
                else if (part.Wide != null) s.Wide(part.Wide(holder));
                else Walk(s, part.Get != null ? part.Get(holder) : part.Field.GetValue(holder), part.Shape);
            }

            internal static void Keep(Sink s, object? value, System.Type type)
            {
                if (Reference) Reflected(s, value, type);
                else Walk(s, value, ShapeOf(type));
            }

            static void Walk(Sink s, object? value, Shape shape)
            {
                if (shape.Tabled) value = Table.Fused((Table?)value);
                else if (shape.Listing != null && value is System.Array) value = listed.GetValue(value, a => System.Activator.CreateInstance(shape.Listing, a)!);
                switch (shape.Kind)
                {
                    case Truth: s.Add((bool)value! ? 1.0 : 0.0); return;
                    case Unit: s.Add((char)value!); return;
                    case Long: s.Wide((ulong)System.Convert.ToInt64(value)); return;
                    case Unsigned: s.Wide(System.Convert.ToUInt64(value)); return;
                    case Numeric:
                        switch (shape.Code)
                        {
                            case System.TypeCode.Int32: s.Add((int)value!); return;
                            case System.TypeCode.Single: s.Add((float)value!); return;
                            case System.TypeCode.Double: s.Add((double)value!); return;
                            default: s.Add(System.Convert.ToDouble(value)); return;
                        }
                    case Words: s.Text((string?)value); return;
                    case Maybe:
                        s.Add(value != null ? 1.0 : 0.0);
                        if (value != null) Walk(s, value, shape.Of!);
                        return;
                    case Struct:
                        foreach (Part part in shape.Parts) Read(s, value!, part);
                        return;
                }
                // An object a frame of the library's holds can be changed with no frame run.
                if (s.Framing > 0 && s.Library && value != null) s.Foreign = true;
                if (!s.Ref(value, value is System.Array { Rank: 1, Length: 0 })) return;
                switch (shape.Kind)
                {
                    case Grid:
                    {
                        var grid = (System.Array)value!;
                        s.Add(grid.GetLength(0));
                        s.Add(grid.GetLength(1));
                        if (!s.Ref(new object(), grid.Length == 0)) return;
                        s.Add(grid.Length);
                        for (int i = 0; i < grid.GetLength(0); i++)
                            for (int j = 0; j < grid.GetLength(1); j++) Walk(s, grid.GetValue(i, j), shape.Of!);
                        return;
                    }
                    case Array:
                    {
                        var array = (System.Array)value!;
                        s.Add(array.Length);
                        if (array is int[] ints && shape.Of!.Code == System.TypeCode.Int32 && shape.Of.Kind == Numeric) foreach (int one in ints) s.Add(one);
                        else if (array is float[] floats && shape.Of!.Code == System.TypeCode.Single && shape.Of.Kind == Numeric) foreach (float one in floats) s.Add(one);
                        else if (array is double[] doubles && shape.Of!.Code == System.TypeCode.Double && shape.Of.Kind == Numeric) foreach (double one in doubles) s.Add(one);
                        else for (int i = 0; i < array.Length; i++) Walk(s, array.GetValue(i), shape.Of!);
                        return;
                    }
                    case List:
                    {
                        if (value is System.Collections.Generic.List<int> ints && shape.Of!.Kind == Numeric) { s.Add(ints.Count); foreach (int one in ints) s.Add(one); return; }
                        if (value is System.Collections.Generic.List<float> floats && shape.Of!.Kind == Numeric) { s.Add(floats.Count); foreach (float one in floats) s.Add(one); return; }
                        if (value is System.Collections.Generic.List<double> doubles && shape.Of!.Kind == Numeric) { s.Add(doubles.Count); foreach (double one in doubles) s.Add(one); return; }
                        var list = (System.Collections.IList)value!;
                        s.Add(list.Count);
                        for (int i = 0; i < list.Count; i++) Walk(s, list[i], shape.Of!);
                        return;
                    }
                    case Keyed:
                    {
                        var slots = Slots((System.Collections.IDictionary)value!, out int freed);
                        s.Add(slots.Length);
                        s.Add(freed + 1);
                        foreach (var slot in slots)
                        {
                            if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }
                            s.Add(1.0);
                            Walk(s, slot.Key, shape.Of!);
                            Walk(s, slot.Value, shape.Valued!);
                        }
                        return;
                    }
                    case Set:
                    {
                        var slots = Slots(value!, out int freed);
                        s.Add(slots.Length);
                        s.Add(freed + 1);
                        foreach (var slot in slots)
                        {
                            if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }
                            s.Add(1.0);
                            Walk(s, slot.Key, shape.Of!);
                        }
                        return;
                    }
                }
                System.Type real = value!.GetType();
                if (real != shape.Real)
                {
                    shape.Number = shape.Numbered ? kinds[real] : 0;
                    shape.Plan = plans.TryGetValue(real, out Plan? coroutine) ? coroutine : null;
                    shape.Body = shape.Plan == null ? PartsOf(real) : null;
                    shape.Real = real;
                }
                if (shape.Numbered) s.Add(shape.Number);
                if (shape.Plan != null)
                {
                    // A frame met outside the library's lists, which a check does not walk.
                    if (s.Quick) s.Met = true;
                    s.Framing++;
                    Frame(s, value, shape.Plan);
                    s.Framing--;
                    return;
                }
                foreach (Part part in shape.Body!) Read(s, value, part);
            }

            // A coroutine: where it stands, then each slot, live or as its zero.
            static void Frame(Sink s, object value, Plan plan)
            {
                if (plan.Parts == null)
                {
                    plan.State2 = PartOf(plan.State);
                    plan.Parts = new Part?[plan.Slots.Length];
                    plan.Zeros = new double[]?[plan.Slots.Length];
                    for (int i = 0; i < plan.Slots.Length; i++)
                    {
                        if (plan.Slots[i] is System.Reflection.FieldInfo field) plan.Parts[i] = PartOf(field);
                        // A slot that is not live is its zero's numbers, which number no object.
                        var zero = new Sink();
                        Walk(zero, Zero(plan.Types[i]), ShapeOf(plan.Types[i]));
                        if (zero.Objects == 0) plan.Zeros[i] = zero.Numbers();
                    }
                }
                int state = (int)(plan.State2!.Number != null ? plan.State2.Number(value) : (int)plan.State.GetValue(value)!) + plan.From;
                s.Add(state);
                bool[]? live = state >= 0 && state < plan.Live.Length ? plan.Live[state] : null;
                for (int i = 0; i < plan.Slots.Length; i++)
                {
                    if (live != null && live[i]) Read(s, value, plan.Parts[i]!);
                    else if (plan.Zeros![i] is double[] zero) foreach (double one in zero) s.Add(one);
                    else Walk(s, Zero(plan.Types[i]), ShapeOf(plan.Types[i]));
                }
            }
        }
    }
";
}
