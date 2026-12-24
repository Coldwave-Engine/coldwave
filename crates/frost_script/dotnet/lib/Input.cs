// A player's actions this step, as Luau's `input.get` and `input.held` read them: never a
// device, so a recording, a test and a hand drive a game alike.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// What the players do.
    public static unsafe class Input
    {
        /// Labels bound to an action on the player's last-used device.
        public static string[] Keys(string action, int player = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            string labels = Calls.Ask(Calls.InputKeys, n, 0, true, action)!;
            return labels.Length == 0 ? System.Array.Empty<string>() : labels.Split('\n');
        }

        /// A player's value for an action this step, -1 to 1 (a button is 0 or 1). Players
        /// count from 0; left out, 0 (Luau's `input.get`).
        public static float Get(string action, int player = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            Calls.Ask(Calls.InputGet, n, 0, false, action);
            return (float)n[0];
        }

        /// The order before: the player first. It still works, and says the new one (W0314).
        [System.Obsolete("W0314: Input.Get(player, action) is now Input.Get(action, player)")]
        public static float Get(int player, string action, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            Calls.Said("Input.Get(player, action)", "Input.Get(action, player)", line);
            return Get(action, player);
        }

        /// The order before: the player first. It still works, and says the new one (W0314).
        [System.Obsolete("W0314: Input.Held(player, action) is now Input.Held(action, player)")]
        public static bool Held(int player, string action, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            Calls.Said("Input.Held(player, action)", "Input.Held(action, player)", line);
            return Held(action, player);
        }

        /// Asks for a player's pointer to be captured (hidden and held, its motion read as
        /// MouseDeltaX and MouseDeltaY), or let go. What the game asks is world state.
        public static void Capture(int player, bool on = true)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            n[1] = on ? 1.0 : 0.0;
            Calls.Ask(Calls.InputCapture, n, 0, false);
        }

        /// Whether the device holds a player's pointer captured, as the game asked and the
        /// system or the browser granted: recorded input, false until it is granted.
        public static bool Captured(int player)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            Calls.Ask(Calls.InputCaptured, n, 0, false);
            return n[0] != 0.0;
        }

        /// Whether a person plays a player: player 0 and each player the project binds a key,
        /// a finger or the pointer to. Recorded input.
        public static bool Person(int player)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            Calls.Ask(Calls.InputPerson, n, 0, false);
            return n[0] != 0.0;
        }

        /// True only on the step a player presses a button action: held this step and not
        /// the step before (Luau's `input.just_pressed`). Recorded input, so a replay agrees.
        public static bool JustPressed(string action, int player = 0) => Edge(Calls.InputPressed, action, player);

        /// True only on the step a player lets a button action go (Luau's `input.just_released`).
        public static bool JustReleased(string action, int player = 0) => Edge(Calls.InputReleased, action, player);

        static bool Edge(int op, string action, int player)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            Calls.Ask(op, n, 0, false, action);
            return n[0] != 0.0;
        }

        /// Whether a player holds a button action: its value is above one half.
        public static bool Held(string action, int player = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = player;
            Calls.Ask(Calls.InputHeld, n, 0, false, action);
            return n[0] != 0.0;
        }
    }
}
