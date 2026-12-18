
    // A module that asks the engine brings in `engine.call` and `engine.math`. Its
    // addresses are the player's own, so a call goes straight to the player's function
    // for C#'s calls (a player with them has it), with one number of the call's sixteen
    // filled in here as the engine's library for C# fills it: how many things the step
    // has made, which the engine hands back (the call's order the engine keeps itself, with
    // the sets the module wrote down: `csharp/calls/pending.rs`). A player without the
    // function refuses the call, and the step stops.
    var coming = 0;
    begun = function () { coming = 0; };
    brought = { env: { memory: memory }, engine: {
      "call": function (op, numbers, texts, lengths, many, back, room, line) {
        var ask = Module["_frost_cs_call"];
        if (!ask) return -1;
        if (!view || view.buffer !== memory.buffer) view = new DataView(memory.buffer);
        view.setFloat64(numbers + 120, coming, true);
        var said = ask(op, numbers, texts, lengths, many, back, room, line);
        if (view.buffer !== memory.buffer) view = new DataView(memory.buffer);
        coming = view.getFloat64(numbers + 120, true);
        return said;
      },
      "math": function (which, x, y) { var maths = Module["_frost_cs_math"]; return maths ? maths(which, x, y) : NaN; }
    } };