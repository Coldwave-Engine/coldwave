// The project's `[tuning]` numbers, as Luau's `tuning.jump`: a name the project has not is
// an error, and a script cannot write one.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The numbers the game is tuned by.
    public static unsafe class Tuning
    {
        /// The tuning value of that name.
        public static double Get(string name)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.Tuning, n, 0, false, name);
            return n[0];
        }
    }
}
