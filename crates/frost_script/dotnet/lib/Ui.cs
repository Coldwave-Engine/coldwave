// The interface, as Luau's `ui.focus`: the node that should have the focus, which the
// interface finds in the world at the end of the step.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The game's interface.
    public static unsafe class Ui
    {
        /// Width and height in design units; an empty style uses the built-in font.
        public static (float Width, float Height) Measure(string text, string style = "")
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.UiMeasure, n, 0, false, text, style);
            return ((float)n[0], (float)n[1]);
        }

        /// Gives a node the focus, when the step returns.
        public static void Focus(Thing node, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, node);
            Calls.Ask(Calls.UiFocus, n, line, false);
        }
    }
}
