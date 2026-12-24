// What a game's own menu asks of the network and is told of it, as Luau's `net.host`,
// `net.join`, `net.cancel`, `net.state` and `net.player`: the requests are output, done by
// the program after the step and never in the world, and once the game plays with other
// players every one of these is refused (E0544), since each peer would be told otherwise.
// `Net.Window` is a number of the project's, and answers always.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The network, as the game's menu sees it before the game plays with others.
    public static unsafe class Net
    {
        /// Hosts a game: in a new room of the project's `[net] relay`, or on `address` (IP:PORT), the project's `[net] address` or a free port.
        public static void Host(string? address = null)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = address is null ? 0 : 1;
            Calls.Ask(Calls.NetHost, n, 0, false, address ?? "");
        }

        /// Joins the room of this code or the host at IP:PORT; with none, any room of this game with a free seat (made when there is none), or the project's `[net] address`.
        public static void Join(string? address = null)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = address is null ? 0 : 1;
            Calls.Ask(Calls.NetJoin, n, 0, false, address ?? "");
        }

        /// Stops hosting or joining.
        public static void Cancel()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.NetCancel, n, 0, false);
        }

        /// Where this machine stands with the network: what a menu draws.
        public static NetState State()
        {
            double* n = stackalloc double[Calls.Room];
            string said = Calls.Ask(Calls.NetState, n, 0, true)!;
            string[] parts = said.Split('\u001f');
            string? Part(int at) => parts.Length > at && parts[at].Length > 0 ? parts[at] : null;
            return new NetState(Part(0) ?? "off", (int)n[0], (int)n[1], (int)n[2], Part(1), Part(2), Part(3), Part(4), Part(5), Part(6));
        }

        /// The player this machine plays, counted from 0, or -1 while it is not known.
        public static int Player()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.NetPlayer, n, 0, false);
            return (int)n[0];
        }

        /// The project's `[net] window`, 0 with no `[net]`: after this many steps nothing is taken back. Answers while the game plays with others too.
        public static int Window()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.NetWindow, n, 0, false);
            return (int)n[0];
        }
    }

    /// What `Net.State()` answers: as Luau's `net.state()` table. `Player` is -1 while
    /// unknown; `Refused` and `RefusedCode` are the last request that could not be done;
    /// `Room` is the code others join by, `Invited` the room whose link opened the game.
    public readonly record struct NetState(string Phase, int Player, int Players, int Joined, string? Address, string? Words, string? RefusedCode, string? Refused, string? Room, string? Invited);
}
