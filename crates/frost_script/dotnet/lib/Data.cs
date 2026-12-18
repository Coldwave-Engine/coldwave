// The project's data files, as Luau's `data`: TOML read when the game loads, each call a
// new table, which the script may change.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The game's data files.
    public static unsafe class Data
    {
        /// A data file the project lists under `data`, by the name it writes: `Data.Get("levels/one.toml").Number("waves.1.count")`.
        public static Table Get(string name)
        {
            double* n = stackalloc double[Calls.Room];
            return Table.Read(Calls.Ask(Calls.DataGet, n, 0, true, name)!);
        }
    }
}
