// What a game keeps between runs, as Luau's `save.get`, `save.set`, `save.delete` and
// `save.slots`: a slot holds a table. Saves are input and output of the game, not the
// world: a call here is done at once.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The game's saves.
    public static unsafe class Save
    {
        /// A copy of what a slot holds, or null when it holds nothing.
        public static Table? Get(string slot)
        {
            double* n = stackalloc double[Calls.Room];
            string text = Calls.Ask(Calls.SaveGet, n, 0, true, slot)!;
            return n[0] != 0 ? Table.Read(text) : null;
        }

        /// Replaces what a slot holds.
        public static void Set(string slot, Table data)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.SaveSet, n, 0, false, slot, data.Write());
        }

        /// Empties a slot.
        public static void Delete(string slot)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.SaveDelete, n, 0, false, slot);
        }

        /// The names of the slots that hold something.
        public static string[] Slots()
        {
            double* n = stackalloc double[Calls.Room];
            string text = Calls.Ask(Calls.SaveSlots, n, 0, true)!;
            return text == "" ? System.Array.Empty<string>() : text.Split('\u001e');
        }
    }
}
