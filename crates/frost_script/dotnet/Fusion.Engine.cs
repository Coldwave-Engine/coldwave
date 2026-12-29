// Fusion, the engine's calls: what a `[FusionCompile]` class asks of the engine while its
// step runs. Under .NET each is a method of the engine's library (`lib/World.cs` and its
// kin), which fills a buffer of sixteen numbers, hands texts beside it and calls the
// engine's one function (`lib/Calls.cs`, `Ask`). With no .NET under it there is no library:
// the walk writes what the library's method would have put in the buffer, as one form,
//
//   (engine OP LINE ((AT number) ...) ((text ...) ...))
//
// and reads what the engine answered with `(out AT)`, a `double` of the same buffer. The
// module then calls the engine through one import (`engine.call`, the function `Web.cs`
// brings in). The sixteen of `Maths` the engine carries out are `(math WHICH x)` and
// `(math WHICH x y)`, the import `engine.math`.
//
// Each method here is its library method line for line: the same numbers at the same
// places, the same texts in the same order, the same line. A text is one written in the
// code, or a string the step made (`"torch_" + k`): that one is worked out where it is
// written, among what else the call is given, and the module copies it into the call's
// buffer (`src/fusion/emit/engine.rs`), stopping the step where .NET's library throws for
// none. `switch` statements are here too. See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// How many texts one call hands the engine at most, and how many code units together:
    /// what the module's buffer for them holds (`src/fusion/emit/engine.rs`).
    public const int MostTexts = 16, MostUnits = 384;

    // The numbers of the engine's calls this walk writes, as `lib/Calls.cs` has them.
    static class Ops
    {
        public const int Find = 1, Has = 2, Get = 3, Set = 4, Spawn = 5, Despawn = 6, Send = 7, RandomOf = 10, InputGet = 11,
            InputHeld = 12, SoundPlay = 13, SoundVolume = 14, SoundEffects = 15, MusicPlay = 16, MusicStop = 17,
            MusicPause = 18, MusicResume = 19, MusicVolume = 20, SceneLoad = 21, SceneName = 22, Tween = 23, FrameSize = 24, Tuning = 25,
            Placed = 26, Print = 27, QuatTurn = 28, QuatLook = 29, QuatMul = 30, QuatSlerp = 31, QuatRotate = 32, Place = 33, PhysicsRay = 35, GroundAt = 51, Emit = 52, Bone = 58, ScreenProject = 59, ScreenRay = 60,
            Events = 8, Event = 9, UiFocus = 34, PhysicsPause = 44, InputKeys = 64,
            StreamLoaded = 61, StreamHold = 62, InputCapture = 65, InputCaptured = 66, InputPressed = 67,
            InputReleased = 68, Timer = 69, Play = 70, FrameSafe = 73, FrameBackground = 74, DataGet = 50, SoundLoop = 77, SoundLoopSet = 78, SoundLoopStop = 79, SoundMono = 91, HapticPlay = 93, HapticOn = 94, InputPerson = 95, NetWindow = 96,
            SaveGet = 46, SaveSet = 47, SaveDelete = 48, SaveSlots = 49,
            PhysicsCast = 36, PhysicsOverlap = 37, PhysicsListed = 38, PhysicsGround = 39, PhysicsMass = 40, PhysicsWheel = 41, PhysicsImpulse = 42, PhysicsForce = 43, PhysicsPaused = 45, PhysicsJoint = 92,
            UiMeasure = 63, Tagged = 71, Checksum = 75, NavRequest = 81, NavPath = 82, NavCancel = 83, NetCancel = 55, NetPlayer = 57, FrameFps = 86, FrameScale = 87, FrameTier = 90, MeshMake = 88, MeshRewrite = 89,
            // No call of .NET's: hands a list of numbers over for the call after it (`crate::fusion::ENGINE_RUN`).
            Run = 0x7F01;
    }

    // The file a call is written in, as a module says it: its name alone, as the game names
    // its file (the walk's copy is `source-N-NAME` in a folder of the cache, whose path would
    // make the module another on every machine). The engine finds the game's file by it.
    static string FileNamed(string path) => System.Text.RegularExpressions.Regex.Replace(System.IO.Path.GetFileName(path), @"^source-\d+-", "");

    static readonly string[] Carried = { "Sin", "Cos", "Tan", "Asin", "Acos", "Atan", "Atan2", "Sinh", "Cosh", "Tanh", "Exp", "Log", "Log2", "Log10", "Pow", "Cbrt" };

    static bool IsLibrary(IMethodSymbol method) => method.ContainingType.ContainingNamespace?.Name == "Coldwave"
        && method.ContainingType.Name is "World" or "Input" or "Tuning" or "Sound" or "SoundLoop" or "Haptic" or "Music" or "Scene" or "Frame" or "Screen" or "Physics" or "Ground" or "Quat" or "Events" or "Ui" or "Data" or "Save" or "Nav" or "Net" or "Mesh"
        && Owned.Engines(method);

    // A text a call hands the engine: written in the code, or made by the step and kept in a local.
    readonly struct Word
    {
        public readonly string Written;
        public readonly string? Made;
        public Word(string written, string? made) => (Written, Made) = (written, made);
        public bool None => Made == null && Written == "";
        public static implicit operator Word(string? written) => new Word(written ?? "", null);
    }

    // One call being written: what it was given, by the name the library's method has for it.
    sealed class Asking
    {
        public readonly Dictionary<string, (string Local, ITypeSymbol Type)> Values = new Dictionary<string, (string, ITypeSymbol)>();
        public readonly Dictionary<string, Word> Texts = new Dictionary<string, Word>();
        public readonly List<string> Before = new List<string>();
        public readonly SortedDictionary<int, string> Numbers = new SortedDictionary<int, string>();
        public readonly List<Word> Said = new List<Word>();
    }

    static string Double(double value) => Literal(value, "f64");

    // What `Nav.Path` answered (`lib/Nav.cs`): none while the path is not found, else its points,
    // which come a few a call, three of three numbers in 3D and five of two elsewhere.
    string? Path(IInvocationOperation call, string id, List<string> read)
    {
        if (call.Type is not INamedTypeSymbol { TypeArguments: { Length: 1 } of } || Value(call.Type) is not string route || Value(of[0]) is not string way
            || of[0].GetMembers("Points").OfType<IPropertySymbol>().First().Type is not IArrayTypeSymbol row || Value(row) is not string rows || Value(row.ElementType) is not string point) return null;
        string found = Temp("found"), partial = Temp("partial"), points = Temp("points"), z = Temp("z"), many = Temp("many"), next = Temp("next"), deep = Temp("deep");
        string more = $"(bin lt i32 (local {next}) (local {many}))";
        string Single(int at) => $"(conv f64 f32 (out {at}))";
        string Each(int count, int sides) => string.Concat(Enumerable.Range(0, count).Select(i => 3 + i * sides).Select(at => $" (if {line} {more} ("
            + $"(set {line} (index (local {points}) (local {next})) (new {point} (Item1 {Single(at)}) (Item2 {Single(at + 1)})))"
            + (sides == 3 ? $" (set {line} (index (local {z}) (local {next})) {Single(at + 2)})" : "")
            + $" (set {line} (local {next}) (bin add i32 (local {next}) (i32 1)))) ())"));
        read.Add($"(let {line} {found} bool (bin ne f64 (out 0) {Double(0)}))");
        read.Add($"(let {line} {partial} bool (bin ne f64 (out 1) {Double(0)}))");
        read.Add($"(let {line} {many} i32 (if i32 (local {found}) (conv f64 i32 (out 2)) (i32 0)))");
        read.Add($"(let {line} {deep} bool (bin ne f64 (out 13) {Double(0)}))");
        read.Add($"(let {line} {points} {rows} (newarray {point} (local {many})))");
        read.Add($"(let {line} {z} f32[] (newarray f32 (if i32 (local {deep}) (local {many}) (i32 0))))");
        read.Add($"(let {line} {next} i32 (i32 0))");
        // The first few came with the answer.
        read.Add($"(while {line} {more} (if {line} (bin gt i32 (local {next}) (i32 0)) ((do {line} (engine {Ops.NavPath} {line} ((0 {id}) (1 (conv i32 f64 (local {next})))) ()))) ()) (if {line} (local {deep}) ({Each(3, 3)}) ({Each(5, 2)})))");
        return $"(if {route} (local {found}) (new {route} (Has (bool 1)) (Value (new {way} (Points (local {points})) (Partial (local {partial})) (Z (local {z}))))) {Zero(call.Type)})";
    }

    // A call of the engine's library, as its form; none for anything else.
    string? Engine(IInvocationOperation call)
    {
        IMethodSymbol method = call.TargetMethod;
        // Each of the engine's maths left takes one number (`lib/Maths.cs`).
        if (IsEngine(method) && method.ContainingType.Name == "Maths" && System.Array.IndexOf(Carried, method.Name) is int which && which >= 0)
            return $"(math {which}{string.Concat(call.Arguments.Select(a => " " + Expression(a.Value)))})";
        // The one thing the library hands back that has calls of its own is a loop of sound.
        if (!IsLibrary(method) || call.Instance != null && method.ContainingType.Name != "SoundLoop") return null;
        string name = method.ContainingType.Name + "." + method.Name;
        var ask = new Asking();
        if (call.Instance is IOperation loop && Value(loop.Type) is string handle)
        {
            string asked = Temp("asked");
            ask.Before.Add($"(let {line} {asked} {handle} {Expression(loop)})");
            ask.Numbers[0] = $"(field (local {asked}) Id)";
        }
        // The line the call says it is asked from, and the file, when the script gives them.
        int? own = null;
        string? file = null;
        foreach (IArgumentOperation argument in call.Arguments)
        {
            IParameterSymbol? to = argument.Parameter;
            if (to == null || to.IsParams) return Refuse(call, $"this way of calling `{name}`");
            // The line and the file of the call are the compiler's to give, and the walk's
            // here; a script that gives one itself gives a constant, or is refused.
            if (to.GetAttributes().Any(a => a.AttributeClass?.Name is "CallerLineNumberAttribute" or "CallerFilePathAttribute"))
            {
                if (argument.ArgumentKind != ArgumentKind.Explicit) continue;
                if (argument.Value.ConstantValue is { HasValue: true, Value: int theirs }) own = theirs;
                else if (argument.Value.ConstantValue is { HasValue: true, Value: string named }) file = named;
                else return Refuse(argument, $"giving `{name}` its `{to.Name}`, which the compiler gives, as other than a constant");
                continue;
            }
            if (IsText(to.Type))
            {
                if (!argument.Value.ConstantValue.HasValue)
                {
                    // Worked out here, in its turn among what the call is given. Where the
                    // library takes none for an empty text (`name ?? ""`), so does this.
                    string made = Temp("asked");
                    ask.Before.Add($"(let {line} {made} str {Expression(argument.Value)})");
                    if (to.NullableAnnotation == NullableAnnotation.Annotated)
                    {
                        string some = Temp("asked");
                        ask.Before.Add($"(let {line} {some} str (if str (isnull (local {made})) {Text("")} (local {made})))");
                        made = some;
                    }
                    ask.Texts[to.Name] = new Word("", made);
                    continue;
                }
                // The library reads a text it is given: for none where one is wanted .NET throws.
                if (argument.Value.ConstantValue.Value == null && to.NullableAnnotation != NullableAnnotation.Annotated)
                    return Refuse(argument, $"giving `{name}` no text (`null`) for `{to.Name}`, which .NET's library reads and throws for");
                ask.Texts[to.Name] = argument.Value.ConstantValue.Value as string;
                continue;
            }
            // A sound's `player` left out is everyone, which crosses as no number at all.
            if (to.Name == "player" && argument.Value.ConstantValue is { HasValue: true, Value: -1 }) continue;
            if (Value(to.Type) is not string kind) return Refuse(argument, $"giving `{name}` a `{to.Type.ToDisplayString()}`");
            string aside = Temp("asked");
            ask.Before.Add($"(let {line} {aside} {kind} {Expression(argument.Value)})");
            ask.Values[to.Name] = (aside, to.Type);
        }
        // A number of the buffer, from what was given under a name.
        string N(string given)
        {
            var (local, type) = ask.Values[given];
            return Number(type) switch
            {
                "f64" => $"(local {local})",
                "bool" => $"(if f64 (local {local}) {Double(1)} {Double(0)})",
                string number => $"(conv {number} f64 (local {local}))",
                _ => "()",
            };
        }
        void Thing(int at, string given)
        {
            string local = ask.Values[given].Local;
            ask.Numbers[at] = $"(conv i32 f64 (field (local {local}) Place))";
            ask.Numbers[at + 1] = $"(conv i32 f64 (field (local {local}) Uses))";
        }
        // A `double?`: whether it has a value, then the value or nothing.
        void Maybe(int at, string given)
        {
            string local = ask.Values[given].Local;
            ask.Numbers[at] = $"(if f64 (field (local {local}) Has) {Double(1)} {Double(0)})";
            ask.Numbers[at + 1] = $"(if f64 (field (local {local}) Has) (field (local {local}) Value) {Double(0)})";
        }
        // One that may be none, as its value or nothing; and what of `flags` has a value, as a sum.
        string Or0(string given)
        {
            string local = ask.Values[given].Local, number = Number(((INamedTypeSymbol)Bind(ask.Values[given].Type)!).TypeArguments[0])!;
            string some = $"(field (local {local}) Value)";
            return $"(if f64 (field (local {local}) Has) {(number == "f64" ? some : $"(conv {number} f64 {some})")} {Double(0)})";
        }
        string Which(double from, params (string Given, double Flag)[] flags)
            => flags.Aggregate(Double(from), (sum, one) => $"(bin add f64 {sum} (if f64 (field (local {ask.Values[one.Given].Local}) Has) {Double(one.Flag)} {Double(0)}))");
        void Put(int at, params string[] given)
        {
            foreach (string one in given) ask.Numbers[at++] = N(one);
        }
        // The one player a sound or a buzz is for, one more than their number.
        void Whose(int at)
        {
            if (ask.Values.ContainsKey("player")) ask.Numbers[at] = $"(bin add f64 {N("player")} {Double(1)})";
        }
        void Four(int at, string given)
        {
            for (int item = 1; item <= 4; item++) ask.Numbers[at++] = $"(field (local {ask.Values[given].Local}) Item{item})";
        }
        void Say(params Word[] texts) => ask.Said.AddRange(texts);
        Word T(string given) => ask.Texts.TryGetValue(given, out Word text) ? text : "";
        // What the engine answered, each number read once, right after the call.
        var read = new List<string>();
        string Out(int at)
        {
            string aside = Temp("answer");
            read.Add($"(let {line} {aside} f64 (out {at}))");
            return $"(local {aside})";
        }
        string Truth(int at) => $"(bin ne f64 {Out(at)} {Double(0)})";
        string Whole(int at) => $"(conv f64 i32 {Out(at)})";
        string Single(int at) => $"(conv f64 f32 {Out(at)})";
        string AThing(int at)
        {
            string place = Whole(at), uses = Whole(at + 1);
            return $"(new {Value(thingOf(call))} (Place {place}) (Uses {uses}))";
        }
        ITypeSymbol thingOf(IOperation op) => model.Compilation.GetTypeByMetadataName("Coldwave.Thing")!;
        string Tuple(params string[] items)
        {
            var parts = Parts(call.Type!).ToList();
            return $"(new {Value(call.Type)}{string.Concat(parts.Select((part, at) => $" ({part.Name} {items[at]})"))})";
        }
        string Where(int at, bool angle)
        {
            string[] items = { Out(at), Out(at + 1), Out(at + 2), Out(at + 3), Out(at + 4), Out(at + 5), Out(at + 6), angle ? Out(at + 7) : Double(0) };
            string[] names = { "X", "Y", "Z", "Qx", "Qy", "Qz", "Qw", "Angle" };
            return $"(new {Value(call.Type)}{string.Concat(names.Select((field, n) => $" ({field} {items[n]})"))})";
        }
        // An answer that may be none: its first number says which, and none is nothing at all.
        string? Some(string whether, string value) => Value(call.Type) is string maybe ? $"(if {maybe} {whether} (new {maybe} (Has (bool 1)) (Value {value})) {Zero(call.Type!)})" : null;
        // What a line or a moved shape met first. Nothing met is no hit.
        string? Met()
        {
            string met = Truth(0), thing = AThing(1);
            string hit = $"(new Hit (Thing {thing}) (X {Out(3)}) (Y {Out(4)}) (Z {Out(5)}) (Nx {Out(6)}) (Ny {Out(7)}) (Nz {Out(8)}) (Fraction {Out(9)}))";
            return Value(call.Type) is string maybe ? $"(new {maybe} (Has {met}) (Value {hit}))" : null;
        }
        // The things of an answer that says how many: an array of them, each asked for by its place.
        string? Listed()
        {
            if (Value(call.Type) is not string things) return null;
            string many = Temp("many"), found = Temp("found"), at = Temp("at");
            read.Add($"(let {line} {many} i32 (conv f64 i32 (out 0)))");
            read.Add($"(let {line} {found} {things} (newarray {Value(thingOf(call))} (local {many})))");
            read.Add($"(let {line} {at} i32 (i32 0))");
            read.Add($"(while {line} (bin lt i32 (local {at}) (local {many})) (do {line} (engine {Ops.PhysicsListed} 0 ((0 (conv i32 f64 (local {at})))) ())) (set {line} (index (local {found}) (local {at})) (new {Value(thingOf(call))} (Place (conv f64 i32 (out 0))) (Uses (conv f64 i32 (out 1))))) (set {line} (local {at}) (bin add i32 (local {at}) (i32 1))))");
            return $"(local {found})";
        }
        int op, said = 0;
        string? gives = null;
        // Where a `Spawn`'s list of components may end as the step runs: each component the
        // step makes, by its place among the texts.
        List<(int At, string Made)>? ends = null;
        // The text of the answer, in a local, for a call that gives text back (`Fusion.Reach.cs`).
        string? answer = null;
        int count = method.Parameters.Length;
        bool Has1(string given) => ask.Values.ContainsKey(given);
        switch (name)
        {
            case "World.Find": op = Ops.Find; Say(T("name")); gives = AThing(0); break;
            case "World.Has": op = Ops.Has; Thing(0, "thing"); Say(T("component")); gives = Truth(0); break;
            case "World.Get": op = Ops.Get; Thing(0, "thing"); Say(T("component"), T("field")); gives = Out(0); break;
            case "World.GetBool": op = Ops.Get; Thing(0, "thing"); Say(T("component"), T("field")); gives = Truth(0); break;
            case "World.GetString": op = Ops.Get; Thing(0, "thing"); Say(T("component"), T("field")); answer = Temp("text"); gives = $"(local {answer})"; break;
            // The labels in one text, a line each; none is no label, not one empty one.
            case "Input.Keys":
                op = Ops.InputKeys; Put(0, "player"); Say(T("action")); answer = Temp("text");
                gives = $"(if str[] (bin eq i32 (length (local {answer})) (i32 0)) (newarray str (i32 0)) (call frost.text.split (local {answer}) {Text("\n")}))";
                break;
            case "Events.Count": op = Ops.Events; said = line; Say(T("name")); gives = Whole(0); break;
            case "Events.At":
                op = Ops.Event; said = line; Put(0, "at"); Say(T("name")); answer = Temp("text");
                if (Value(call.Type) is not string happened) return Refuse(call, $"calling `{name}`");
                gives = $"(new {happened} (Thing {AThing(0)}) (Other {AThing(2)}) (Kind {Whole(4)}) (Number {Out(5)}) (Text (if str (bin eq f64 {Out(4)} {Double(2)}) (local {answer}) {Text("")})))";
                break;
            // A data file's values in one text, read into the engine's own table (`Fusion.Data.cs`).
            case "Data.Get":
                op = Ops.DataGet; Say(T("name")); answer = Temp("text");
                if (Tabled(answer) is not string table) return Refuse(call, $"calling `{name}`");
                gives = table;
                break;
            // The game's saves (`lib/Save.cs`): done at once, as .NET's library does them. A slot
            // holds a table: what it holds is read as a data file's is, none when the first
            // number says the slot holds nothing; what is kept is the table's text, written
            // by the library's table as .NET's writes it.
            case "Save.Get":
                op = Ops.SaveGet; Say(T("slot")); answer = Temp("text");
                if (Tabled(answer) is not string held || Value(call.Type) is not string kind) return Refuse(call, $"calling `{name}`");
                gives = $"(if {kind} {Truth(0)} {held} (null {kind}))";
                break;
            case "Save.Set":
                if (Lib("FusedTable") is not INamedTypeSymbol written) return Refuse(call, $"calling `{name}`");
                op = Ops.SaveSet;
                string text = Temp("asked");
                ask.Before.Add($"(let {line} {text} str (call {Fn(written, "Write", m => true)} (nonnull (local {ask.Values["data"].Local}))))");
                Say(T("slot"), new Word("", text));
                break;
            case "Save.Delete": op = Ops.SaveDelete; Say(T("slot")); break;
            case "Save.Slots":
                op = Ops.SaveSlots; answer = Temp("text");
                gives = $"(if str[] (bin eq i32 (length (local {answer})) (i32 0)) (newarray str (i32 0)) (call frost.text.split (local {answer}) {Text("\u001e")}))";
                break;
            case "Ui.Focus": op = Ops.UiFocus; said = line; Thing(0, "node"); break;
            case "Physics.Pause": op = Ops.PhysicsPause; said = line; Put(0, "on"); break;
            case "World.Set":
                op = Ops.Set; said = line;
                Thing(0, "thing");
                bool worded = ask.Texts.ContainsKey("value");
                ask.Numbers[2] = Double(worded ? 2 : Number(ask.Values["value"].Type) == "bool" ? 1 : 0);
                ask.Numbers[3] = worded ? Double(0) : N("value");
                Say(T("component"), T("field"), worded ? T("value") : "");
                // Names written in the code: .NET's library writes this down to hand over
                // later (`FieldSite.Set`, which the generator puts at such a call), and so
                // does Fusion's host (`calls/pending.rs`), which this number tells.
                bool Written(string given) => call.Arguments.FirstOrDefault(a => a.Parameter?.Name == given)?.Value.Syntax is LiteralExpressionSyntax literal && literal.IsKind(SyntaxKind.StringLiteralExpression);
                if (Written("component") && Written("field")) ask.Numbers[13] = Double(1);
                break;
            case "World.Spawn":
                op = Ops.Spawn; said = line;
                // The name, or nothing for none; then the components up to the first not given.
                // The library hands on those up to the first that is empty, so a component
                // the step makes ends the list where it is empty: the call is written once for
                // each place the list can end, and which is made is chosen as the step runs.
                Say(T("name"), T("a"));
                foreach (string more in new[] { "b", "c", "d", "e", "f", "g", "h" })
                {
                    if (T(more).None) break;
                    if (T(more).Made is string made) (ends ??= new List<(int, string)>()).Add((ask.Said.Count, made));
                    Say(T(more));
                }
                gives = AThing(0);
                break;
            case "World.Despawn": op = Ops.Despawn; said = line; Thing(0, "thing"); gives = Truth(0); break;
            case "World.Send":
                op = Ops.Send; said = line;
                Thing(0, "thing");
                bool words = ask.Texts.ContainsKey("value");
                ask.Numbers[2] = Double(words ? 2 : !Has1("value") ? -1 : Number(ask.Values["value"].Type) == "bool" ? 1 : 0);
                ask.Numbers[3] = words || !Has1("value") ? Double(0) : N("value");
                Say(T("name"), words ? T("value") : "");
                break;
            case "World.Random" when count == 0: op = Ops.RandomOf; ask.Numbers[0] = Double(0); gives = Out(0); break;
            case "World.Random" when count == 1: op = Ops.RandomOf; ask.Numbers[0] = Double(1); Put(1, "most"); gives = Whole(0); break;
            case "World.Random": op = Ops.RandomOf; ask.Numbers[0] = Double(2); Put(1, "least", "most"); gives = Whole(0); break;
            case "World.Emit": op = Ops.Emit; said = line; Thing(0, "thing"); Put(2, "count"); gives = AThing(0); break;
            case "World.Tween":
                op = Ops.Tween; said = line;
                Thing(0, "thing"); Put(2, "to", "seconds"); Maybe(5, "from");
                Say(T("component"), T("field"), T("ease"), T("loop"), T("done"));
                gives = AThing(0);
                break;
            case "World.Timer": op = Ops.Timer; said = line; Thing(0, "thing"); Put(2, "seconds", "loop"); Say(T("name")); gives = AThing(0); break;
            case "World.Play": op = Ops.Play; said = line; Thing(0, "thing"); Maybe(2, "fade"); Say(T("clip")); break;
            case "World.Place": op = Ops.Place; said = line; Thing(0, "thing"); Put(2, "x", "y", "z", "qx", "qy", "qz", "qw"); break;
            case "World.Placed": op = Ops.Placed; Thing(0, "thing"); gives = Where(0, true); break;
            case "World.Bone": op = Ops.Bone; Thing(0, "thing"); Say(T("joint")); gives = Where(0, false); break;
            case "World.Print": op = Ops.Print; said = line; Say(T("line"), file ?? FileNamed(call.Syntax.SyntaxTree.FilePath)); break;
            case "Input.Get" when method.Parameters[0].Name == "action": op = Ops.InputGet; Put(0, "player"); Say(T("action")); gives = Single(0); break;
            case "Input.Held" when method.Parameters[0].Name == "action": op = Ops.InputHeld; Put(0, "player"); Say(T("action")); gives = Truth(0); break;
            case "Input.JustPressed": op = Ops.InputPressed; Put(0, "player"); Say(T("action")); gives = Truth(0); break;
            case "Input.JustReleased": op = Ops.InputReleased; Put(0, "player"); Say(T("action")); gives = Truth(0); break;
            case "Input.Capture": op = Ops.InputCapture; Put(0, "player", "on"); break;
            case "Input.Captured": op = Ops.InputCaptured; Put(0, "player"); gives = Truth(0); break;
            case "Input.Person": op = Ops.InputPerson; Put(0, "player"); gives = Truth(0); break;
            case "Net.Window": op = Ops.NetWindow; gives = Whole(0); break;
            case "Net.Player": op = Ops.NetPlayer; gives = Whole(0); break;
            case "Net.Cancel": op = Ops.NetCancel; break;
            case "Tuning.Get": op = Ops.Tuning; Say(T("name")); gives = Out(0); break;
            case "Sound.Play":
                op = Ops.SoundPlay;
                Put(0, "volume", "pitch", "vary"); Thing(3, "at"); Maybe(5, "x"); Maybe(7, "near"); Maybe(9, "far"); Whose(11);
                Say(T("name"));
                break;
            case "Sound.Loop":
                op = Ops.SoundLoop;
                Put(0, "volume", "pitch"); ask.Numbers[2] = Or0("pan"); Thing(3, "at"); ask.Numbers[5] = Or0("times"); ask.Numbers[6] = Or0("cutoff");
                ask.Numbers[7] = Which(3, ("pan", 4), ("times", 8), ("cutoff", 16)); Whose(8);
                Say(T("name"));
                gives = $"(new {Value(call.Type)} (Id {Out(0)}))";
                break;
            case "SoundLoop.Set":
                op = Ops.SoundLoopSet;
                ask.Numbers[1] = Or0("volume"); ask.Numbers[2] = Or0("pitch"); ask.Numbers[3] = Or0("pan"); Thing(4, "at"); ask.Numbers[6] = Or0("cutoff");
                ask.Numbers[7] = Which(0, ("volume", 1), ("pitch", 2), ("pan", 4), ("cutoff", 16));
                break;
            case "SoundLoop.Stop": op = Ops.SoundLoopStop; break;
            case "Sound.Volume": op = Ops.SoundVolume; Put(0, "level"); break;
            case "Sound.Effects": op = Ops.SoundEffects; Put(0, "level"); break;
            case "Sound.Mono": op = Ops.SoundMono; Put(0, "on"); break;
            case "Haptic.Play": op = Ops.HapticPlay; Whose(0); Say(T("kind")); break;
            case "Haptic.On" when count == 0: op = Ops.HapticOn; ask.Numbers[0] = ask.Numbers[1] = Double(0); gives = Truth(0); break;
            case "Haptic.On": op = Ops.HapticOn; Put(0, "on"); ask.Numbers[1] = Double(1); gives = Truth(0); break;
            case "Music.Play": op = Ops.MusicPlay; Put(0, "volume", "crossfade"); Say(T("name")); break;
            case "Music.Stop": op = Ops.MusicStop; Put(0, "seconds"); ask.Numbers[1] = Double(0); Say(""); break;
            case "Music.Pause": op = Ops.MusicPause; ask.Numbers[0] = ask.Numbers[1] = Double(0); Say(""); break;
            case "Music.Resume": op = Ops.MusicResume; ask.Numbers[0] = ask.Numbers[1] = Double(0); Say(""); break;
            case "Music.Volume": op = Ops.MusicVolume; Put(0, "level", "seconds"); Say(""); break;
            case "Scene.Load": op = Ops.SceneLoad; said = line; Say(T("name")); break;
            case "Scene.Name": op = Ops.SceneName; answer = Temp("text"); gives = $"(local {answer})"; break;
            case "Scene.Loaded": op = Ops.StreamLoaded; Put(0, "x", "z"); gives = Truth(0); break;
            case "Scene.Hold": op = Ops.StreamHold; said = line; Put(0, "x", "z", "on"); break;
            case "Frame.Size": op = Ops.FrameSize; gives = Tuple(Single(0), Single(1)); break;
            case "Frame.Safe": op = Ops.FrameSafe; gives = Tuple(Single(0), Single(1), Single(2), Single(3)); break;
            case "Frame.Background": op = Ops.FrameBackground; said = line; Put(0, "colour"); break;
            case "Screen.Project": op = Ops.ScreenProject; Thing(0, "camera"); Put(2, "x", "y", "z"); gives = Tuple(Out(0), Out(1), Out(2)); break;
            case "Screen.Ray": op = Ops.ScreenRay; Thing(0, "camera"); Put(2, "x", "y"); gives = Tuple(Out(0), Out(1), Out(2), Out(3), Out(4), Out(5)); break;
            case "Physics.Linecast":
                op = Ops.PhysicsRay;
                bool flat = count == 6;
                ask.Numbers[0] = Double(flat ? 2 : 3);
                if (flat) Put(1, "x1", "y1", "x2", "y2");
                else Put(1, "x1", "y1", "z1", "x2", "y2", "z2");
                Put(7, "mask"); Thing(8, "ignore");
                if ((gives = Met()) == null) return Refuse(call, $"calling `{name}`");
                break;
            // A line as long as the distance, along a direction of any length: the library's own sums.
            case "Physics.Raycast":
                op = Ops.PhysicsRay;
                string[] axes = count == 7 ? new[] { "x", "y" } : new[] { "x", "y", "z" };
                string squares = axes.Select(axis => $"(bin mul f64 {N("d" + axis)} {N("d" + axis)})").Aggregate((sum, one) => $"(bin add f64 {sum} {one})");
                string along = Temp("along");
                ask.Before.Add($"(let {line} {along} f64 (bin div f64 {N("distance")} (sqrt f64 {squares})))");
                ask.Numbers[0] = Double(axes.Length);
                Put(1, axes);
                for (int axis = 0; axis < axes.Length; axis++) ask.Numbers[1 + axes.Length + axis] = $"(bin add f64 {N(axes[axis])} (bin mul f64 {N("d" + axes[axis])} (local {along})))";
                Put(7, "mask"); Thing(8, "ignore");
                if ((gives = Met()) == null) return Refuse(call, $"calling `{name}`");
                break;
            // A box, a ball or a capsule moved: its size, then the move; in 3D its shape last.
            case "Physics.Cast" or "Physics.CastSphere" or "Physics.CastCapsule":
                op = Ops.PhysicsCast;
                bool box = method.Name == "Cast", moved2 = box && count == 8;
                ask.Numbers[0] = Double(moved2 ? 2 : 3);
                if (moved2) Put(1, "x", "y", "w", "h", "dx", "dy");
                else Put(1, "x", "y", "z", "w", method.Name == "CastSphere" ? "w" : "h", box ? "d" : "w", "dx", "dy", "dz");
                Put(10, "mask"); Thing(11, "ignore");
                if (!moved2) ask.Numbers[13] = Double(box ? 0 : method.Name == "CastSphere" ? 1 : 2);
                if ((gives = Met()) == null) return Refuse(call, $"calling `{name}`");
                break;
            case "Physics.Overlap" or "Physics.OverlapSphere" or "Physics.OverlapCapsule":
                op = Ops.PhysicsOverlap;
                bool boxed = method.Name == "Overlap", level = boxed && count == 6;
                ask.Numbers[0] = Double(level ? 2 : 3);
                if (level) Put(1, "x", "y", "w", "h");
                else Put(1, "x", "y", "z", "w", method.Name == "OverlapSphere" ? "w" : "h", boxed ? "d" : "w");
                Put(7, "mask"); Thing(8, "ignore");
                if (!level) ask.Numbers[10] = Double(boxed ? 0 : method.Name == "OverlapSphere" ? 1 : 2);
                gives = Listed();
                break;
            case "World.Tagged": op = Ops.Tagged; Say(T("tag")); gives = Listed(); break;
            case "Physics.Ground": op = Ops.PhysicsGround; Thing(0, "mover"); gives = AThing(0); break;
            case "Physics.Paused": op = Ops.PhysicsPaused; gives = Truth(0); break;
            case "Physics.Mass":
                op = Ops.PhysicsMass; Thing(0, "thing");
                gives = Some(Truth(0), Out(1));
                break;
            case "Physics.Joint":
                op = Ops.PhysicsJoint; Thing(0, "thing");
                gives = Some(Truth(0), $"(new JointState (At {Out(1)}) (Rate {Out(2)}) (Effort {Out(3)}) (Limit {Whole(4)}) (Fx {Out(5)}) (Fy {Out(6)}) (Fz {Out(7)}))");
                break;
            // Four wheels, each asked for alone; none of them when the first is of no car.
            case "Physics.Wheels":
                op = Ops.PhysicsWheel;
                if (Value(call.Type) is not string wheels) return Refuse(call, $"calling `{name}`");
                string all = Temp("wheels"), each = Temp("wheel"), car = ask.Values["car"].Local;
                gives = $"(if {wheels} (bin lt i32 (local {each}) (i32 4)) (null {wheels}) (local {all}))";
                ask.Before.Add($"(let {line} {all} {wheels} (newarray Wheel (i32 4)))");
                ask.Before.Add($"(let {line} {each} i32 (i32 0))");
                Thing(0, "car"); ask.Numbers[2] = $"(conv i32 f64 (local {each}))";
                string Wheel() => $"(set {line} (index (local {all}) (local {each})) (new Wheel{string.Concat(new[] { "X", "Y", "Z", "Qx", "Qy", "Qz", "Qw" }.Select((field, n) => $" ({field} (out {n + 1}))"))} (Touching (bin ne f64 (out 8) {Double(0)}))))";
                // Asked here, once for each wheel: the call itself asks nothing more.
                ask.Before.Add($"(while {line} (bin lt i32 (local {each}) (i32 4)) (do {line} (engine {op} 0 ({string.Join(" ", ask.Numbers.Select(n => $"({n.Key} {n.Value})"))}) ())) (if {line} (bin eq f64 (out 0) {Double(0)}) ((break {line})) ()) {Wheel()} (set {line} (local {each}) (bin add i32 (local {each}) (i32 1))))");
                return $"(seq {wheels} ({string.Join(" ", ask.Before)}) {gives})";
            case "Physics.Impulse" or "Physics.Force":
                op = method.Name == "Impulse" ? Ops.PhysicsImpulse : Ops.PhysicsForce; said = line;
                string[] pushed = ask.Values["push"].Type.Name == "Vec2" ? new[] { "X", "Y" } : new[] { "X", "Y", "Z" };
                ask.Numbers[0] = Double(pushed.Length); Thing(1, "thing");
                int place = 3;
                foreach (string axis in pushed) ask.Numbers[place++] = $"(field (local {ask.Values["push"].Local}) {axis})";
                ask.Numbers[place++] = Double(Has1("at") ? 1 : 0);
                if (Has1("at")) foreach (string axis in pushed) ask.Numbers[place++] = $"(field (local {ask.Values["at"].Local}) {axis})";
                gives = Truth(0);
                break;
            // The lists handed over one after another, none for one that is none, then the call with
            // how many of each: what the library writes down as one record (`lib/Writes.cs`).
            case "Mesh.Make" or "Mesh.Rewrite":
                op = method.Name == "Make" ? Ops.MeshMake : Ops.MeshRewrite; said = line; Say(T("name"));
                foreach (var (list, slot) in new[] { ("points", 0), ("triangles", 1), ("normals", 2), ("uvs", 3), ("colors", 4) })
                {
                    if (!Has1(list)) continue;
                    string mesh = ask.Values[list].Local;
                    ask.Before.Add($"(if {line} {(slot < 2 ? "(bool 0)" : $"(isnull (local {mesh}))")} () ((do {line} (engine {Ops.Run} 0 () ((local {mesh}))))))");
                    ask.Numbers[slot] = $"(if f64 (isnull (local {mesh})) {Double(0)} (conv i32 f64 (length (local {mesh}))))";
                }
                break;
            case "Ui.Measure": op = Ops.UiMeasure; Say(T("text"), T("style")); gives = Tuple(Single(0), Single(1)); break;
            case "World.Checksum": op = Ops.Checksum; answer = Temp("text"); gives = $"(local {answer})"; break;
            case "Frame.Fps": op = Ops.FrameFps; if (count > 0) { said = line; Put(0, "fps"); ask.Numbers[1] = Double(1); } gives = Whole(0); break;
            case "Frame.Scale": op = Ops.FrameScale; if (count > 0) { said = line; Put(0, "scale"); ask.Numbers[1] = Double(1); } gives = Single(0); break;
            // No tier is no text, not an empty one.
            case "Frame.Tier" when count == 0: op = Ops.FrameTier; answer = Temp("text"); gives = $"(if str (bin eq i32 (length (local {answer})) (i32 0)) (null str) (local {answer}))"; break;
            case "Frame.Tier": op = Ops.FrameTier; said = line; ask.Numbers[0] = Double(1); Say(T("tier")); answer = Temp("text"); gives = $"(local {answer})"; break;
            case "Nav.Request":
                op = Ops.NavRequest; said = line;
                if (method.Parameters.Any(p => p.Name == "z1")) Put(0, "x1", "y1", "z1", "x2", "y2", "z2");
                else Put(0, "x1", "y1", "x2", "y2");
                ask.Numbers[6] = Double(method.Parameters.Any(p => p.Name == "z1") ? 1 : 0);
                gives = Whole(0);
                break;
            case "Nav.Path":
                op = Ops.NavPath; said = line; Put(0, "id"); ask.Numbers[1] = Double(0);
                if ((gives = Path(call, N("id"), read)) == null) return Refuse(call, $"calling `{name}`");
                break;
            case "Nav.Cancel": op = Ops.NavCancel; said = line; Put(0, "id"); gives = Truth(0); break;
            // A turn handed in is its four numbers; one given back is the answer's first four.
            case "Quat.Turn": op = Ops.QuatTurn; Put(0, "yaw", "pitch", "roll"); gives = Tuple(Out(0), Out(1), Out(2), Out(3)); break;
            case "Quat.Look": op = Ops.QuatLook; Put(0, "x", "y", "z"); gives = Tuple(Out(0), Out(1), Out(2), Out(3)); break;
            case "Quat.Mul": op = Ops.QuatMul; Four(0, "a"); Four(4, "b"); gives = Tuple(Out(0), Out(1), Out(2), Out(3)); break;
            case "Quat.Slerp": op = Ops.QuatSlerp; Four(0, "a"); Four(4, "b"); Put(8, "t"); gives = Tuple(Out(0), Out(1), Out(2), Out(3)); break;
            case "Quat.Rotate": op = Ops.QuatRotate; Four(0, "q"); Put(4, "x", "y", "z"); gives = Tuple(Out(0), Out(1), Out(2)); break;
            case "Ground.At":
                op = Ops.GroundAt;
                Put(0, "x", "z");
                if (Value(call.Type) is not string ground || ((INamedTypeSymbol)call.Type!).TypeArguments[0] is not ITypeSymbol found || Parts(found).ToList() is not { Count: 4 } has) return Refuse(call, $"calling `{name}`");
                // No ground is no thing: nothing is made for it. The layers are as many as the
                // answer says (the engine gives four at most), each a number after it.
                string under = AThing(0), height = Out(2), normal = $"(new {Value(has[2].Type)} (Item1 {Out(3)}) (Item2 {Out(4)}) (Item3 {Out(5)}))", many = Whole(6);
                string[] weights = { Out(7), Out(8), Out(9), Out(10) };
                string where = Temp("ground"), layers = Temp("layers");
                read.Add($"(let {line} {where} {Value(has[0].Type)} {under})");
                read.Add($"(let {line} {layers} f64[] (null f64[]))");
                read.Add($"(if {line} (bin ne i32 (field (local {where}) Place) (i32 0)) ((set {line} (local {layers}) (newarray f64 {many})){string.Concat(weights.Select((weight, at) => $" (if {line} (bin gt i32 (length (local {layers})) (i32 {at})) ((set {line} (index (local {layers}) (i32 {at})) {weight})) ())"))}) ())");
                gives = $"(if {ground} (bin ne i32 (field (local {where}) Place) (i32 0)) (new {ground} (Has (bool 1)) (Value (new {Value(found)} ({has[0].Name} (local {where})) ({has[1].Name} {height}) ({has[2].Name} {normal}) ({has[3].Name} (local {layers}))))) {Zero(call.Type!)})";
                break;
            default:
                return Refuse(call, $"calling `{name}` (of the engine's calls Fusion has not yet `Net.Host`, `Net.Join`, `Net.State`, `World.GetText` and the names calls had before they were renamed)");
        }
        if (ask.Said.Count > MostTexts || ask.Said.Sum(text => text.Written.Length) > MostUnits)
            return Refuse(call, $"`{name}` with more than {MostTexts} texts or {MostUnits} characters of text in one call");
        string numbers = string.Join(" ", ask.Numbers.Select(n => $"({n.Key.ToString(CultureInfo.InvariantCulture)} {n.Value})"));
        // A call that takes its line takes the one the script gave, when it gave one.
        if (said != 0 || own != null && method.Parameters.Any(p => p.GetAttributes().Any(a => a.AttributeClass?.Name == "CallerLineNumberAttribute"))) said = own ?? said;
        string Asked(int count) => $"{op} {System.Math.Max(0, said)} ({numbers}) ({string.Join(" ", ask.Said.Take(count).Select(text => text.Made == null ? Text(text.Written) : $"(local {text.Made})"))})";
        if (answer != null) Answered(ask.Before, Asked(ask.Said.Count), answer);
        else if (ends == null) ask.Before.Add($"(do {line} (engine {Asked(ask.Said.Count)}))");
        else
        {
            // From the last place the list can end to the first: an empty one there ends it.
            string chosen = $"(do {line} (engine {Asked(ask.Said.Count)}))";
            for (int at = ends.Count - 1; at >= 0; at--)
                chosen = $"(if {line} (bin eq i32 (length (local {ends[at].Made})) (i32 0)) ((do {line} (engine {Asked(ends[at].At)}))) ({chosen}))";
            ask.Before.Add(chosen);
        }
        ask.Before.AddRange(read);
        string type = call.Type == null || call.Type.SpecialType == SpecialType.System_Void ? "()" : Value(call.Type) ?? "()";
        return $"(seq {type} ({string.Join(" ", ask.Before)}){(gives == null ? "" : " " + gives)})";
    }

    // `switch` as a statement: the value worked out once, then each section whose labels
    // match in the order written, the `default` last wherever it stands. A section ends
    // with `break`, `return`, `continue` or `throw`; a `break` anywhere else in it would
    // leave the `switch` from inside something: the sections are then one pass of a loop.
    bool Switch(ISwitchOperation chosen)
    {
        if (Value(chosen.Value.Type) is not string of) return false;
        bool leaves(IOperation op) => op is IBranchOperation { BranchKind: BranchKind.Break } left && SymbolEqualityComparer.Default.Equals(left.Target, chosen.ExitLabel);
        // The statements of a section without the `break` that ends it.
        List<IOperation> body(IEnumerable<IOperation> all)
        {
            var kept = all.ToList();
            if (kept.Count > 0 && leaves(kept[^1])) kept.RemoveAt(kept.Count - 1);
            else if (kept.Count == 1 && kept[0] is IBlockOperation block) return body(block.Operations);
            return kept;
        }
        var sections = new List<(string? When, List<IOperation> Body, bool Otherwise)>();
        // A `break` that leaves the `switch` from inside a statement of a section
        // (`if (!near) break;`): the sections are then one pass of a loop, which such a
        // `break` leaves. A `continue` of a loop around the `switch` would go round that pass
        // instead, and is refused there.
        bool inside = false;
        string value = Temp("switch");
        foreach (ISwitchCaseOperation section in chosen.Cases)
        {
            string? when = null;
            bool otherwise = false;
            foreach (ICaseClauseOperation clause in section.Clauses)
            {
                string? one;
                switch (clause)
                {
                    case IDefaultCaseClauseOperation:
                        otherwise = true;
                        continue;
                    case ISingleValueCaseClauseOperation single when of == "str":
                        one = Absent(single.Value) ? $"(isnull (local {value}))" : $"(call frost.text.same (local {value}) {Expression(single.Value)})";
                        break;
                    case ISingleValueCaseClauseOperation single when Number(chosen.Value.Type) != null:
                        one = Same(of, $"(local {value})", single.Value, chosen.Value.Type!);
                        break;
                    // `case null:` and `case 3:` of what may be none.
                    case ISingleValueCaseClauseOperation single when Absent(single.Value):
                        one = Nullable(chosen.Value.Type) ? $"(not bool (field (local {value}) Has))" : $"(isnull (local {value}))";
                        break;
                    case ISingleValueCaseClauseOperation { Value: var some } when Nullable(chosen.Value.Type) && ((INamedTypeSymbol)Bind(chosen.Value.Type)!).TypeArguments[0] is var under && Number(under) is string number:
                        one = $"(andalso (field (local {value}) Has) {Same(number, $"(field (local {value}) Value)", some is IConversionOperation { Operand: var bare } ? bare : some, under)})";
                        break;
                    case IPatternCaseClauseOperation matched:
                        one = Pattern(matched.Pattern, $"(local {value})", chosen.Value.Type!);
                        if (one == null) return false;
                        if (matched.Guard != null) one = $"(andalso {one} {Expression(matched.Guard)})";
                        break;
                    default:
                        return false;
                }
                when = when == null ? one : $"(orelse {when} {one})";
            }
            var statements = body(section.Body);
            inside |= statements.SelectMany(s => s.DescendantsAndSelf()).Any(leaves);
            sections.Add((when, statements, otherwise));
        }
        Line($"(let {line} {value} {of} {Expression(chosen.Value)})");
        if (inside)
        {
            var own = chosen.Descendants().OfType<ILoopOperation>().Select(loop => loop.ContinueLabel).ToHashSet(SymbolEqualityComparer.Default);
            if (chosen.Descendants().OfType<IBranchOperation>().FirstOrDefault(b => b.BranchKind == BranchKind.Continue && !own.Contains(b.Target)) is IBranchOperation round)
            {
                Refuse(round, "a `continue` inside a `switch` a `break` leaves from inside one of its statements");
                return true;
            }
            Line($"(loop {line}");
            Line(" (");
            Line(" )");
            Line(" ()");
            Line(" (");
            Line(" )");
            depth++;
            loops++;
        }
        // The `default` section goes last. One that has `case` labels too is tried where it
        // stands: whether one of them matches is worked out there, once, and no later section
        // is taken when it does.
        string? also = sections.Any(s => s.Otherwise && s.When != null) ? Temp("default") : null;
        var ordered = sections.Where(s => !s.Otherwise).Select(s => (s.When, s.Body)).Concat(sections.Where(s => s.Otherwise).Take(1).Select(s => ((string?)null, s.Body))).ToList();
        int after = sections.FindIndex(s => s.Otherwise);
        int opened = 0;
        for (int at = 0; at < ordered.Count; at++)
        {
            var (when, statements) = ordered[at];
            if (also != null && at == after) Line($"(let {line} {also} bool {sections[after].When})");
            if (also != null && at >= after && when != null) when = $"(andalso (not bool (local {also})) {when})";
            if (when != null)
            {
                Line($"(if {line} {when}");
                Line(" (");
            }
            depth++;
            foreach (IOperation statement in statements) Statement(statement);
            depth--;
            if (when == null) break;
            Line(" )");
            Line(" (");
            depth++;
            opened++;
        }
        for (; opened > 0; opened--)
        {
            depth--;
            Line(" ))");
        }
        if (inside)
        {
            Line($"(break {line})");
            loops--;
            depth--;
            Line(")");
        }
        return true;
    }
}
