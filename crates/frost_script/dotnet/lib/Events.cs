// The world's events this step, as Luau's `events` lists them: what physics, the interface,
// animation and scripts sent. `World.Send` sends one.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The events queued this step.
    public static unsafe class Events
    {
        /// How many events of that name are queued this step.
        public static int Count(string name, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.Events, n, line, false, name);
            return (int)n[0];
        }

        /// The events of that name queued this step, to walk with `foreach (Event e in
        /// Events.Read("contact_enter"))`: no list is made, each is read as it is reached.
        public static EventList Read(string name, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0) => new EventList(name, Count(name, line));

        /// The event of that name at `at`, from 0 to `Count(name)` less one, in the order sent.
        public static Event At(string name, int at, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = at;
            string? text = Calls.Ask(Calls.Event, n, line, true, name);
            return new Event { Thing = Calls.Take(n, 0), Other = Calls.Take(n, 2), Kind = (EventValue)(int)n[4], Number = n[5], Text = n[4] == 2 ? text! : "" };
        }
    }

    /// The events of one name this step, as `Events.Read` gives them: `Count`, `[at]`, and a
    /// `foreach` that makes nothing on the heap.
    public readonly struct EventList
    {
        readonly string name;
        /// How many there are.
        public readonly int Count;
        internal EventList(string name, int count) => (this.name, Count) = (name, count);
        /// The one at `at`, from 0, in the order sent.
        public Event this[int at] => Events.At(name, at, 0);
        public Enumerator GetEnumerator() => new Enumerator(name, Count);

        /// Walks the events one by one.
        public struct Enumerator
        {
            readonly string name;
            readonly int count;
            int at;
            internal Enumerator(string name, int count) => (this.name, this.count, at) = (name, count, -1);
            public bool MoveNext() => ++at < count;
            public readonly Event Current => Events.At(name, at, 0);
        }
    }

    /// What an event carries.
    public enum EventValue { Nothing = -1, Number = 0, Truth = 1, Text = 2 }

    /// One event: the thing it is about, the other thing of an event between two (what
    /// touched it, what came into it), and what it carries.
    public struct Event
    {
        public Thing Thing, Other;
        public EventValue Kind;
        /// The number it carries, or 1 or 0 for true or false.
        public double Number;
        public string Text;
    }
}
