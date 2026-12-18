// The frame, as Luau's `frame.size`, `frame.safe` and `frame.background`, in frame units,
// and what the game asks of the display, as Luau's `frame.fps`, `frame.scale` and `frame.tier`.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// The frame the game is drawn in.
    public static unsafe class Frame
    {
        /// The frame's width and height.
        public static (float Width, float Height) Size()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.FrameSize, n, 0, false);
            return ((float)n[0], (float)n[1]);
        }

        /// How far in from the frame's left, right, top and bottom its safe part begins:
        /// a phone's notch, island and home bar under a frame that runs under them. All 0
        /// on a desktop.
        public static (float Left, float Right, float Top, float Bottom) Safe()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.FrameSafe, n, 0, false);
            return ((float)n[0], (float)n[1], (float)n[2], (float)n[3]);
        }

        /// The colour behind everything from now on, 0xRRGGBB.
        public static void Background(int colour, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = colour;
            Calls.Ask(Calls.FrameBackground, n, line, false);
        }

        /// The most pictures a second the game asks to be drawn: 0 is as many as the display
        /// shows. What the game asked, never what a screen made of it.
        public static int Fps()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = n[1] = 0;
            Calls.Ask(Calls.FrameFps, n, 0, false);
            return (int)n[0];
        }

        /// Asks for at most `fps` pictures a second from now on, 1 to 240, or 0 for as many
        /// as the display shows. The steps stay sixty a second.
        public static int Fps(int fps, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = fps;
            n[1] = 1;
            Calls.Ask(Calls.FrameFps, n, line, false);
            return (int)n[0];
        }

        /// How large a 3D game's scene is drawn, of the frame each way: 1 is its own pixels.
        public static float Scale()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = n[1] = 0;
            Calls.Ask(Calls.FrameScale, n, 0, false);
            return (float)n[0];
        }

        /// Draws a 3D game's scene at `scale` of the frame each way from now on, 0.5 to 1,
        /// with the interface over it at the frame's own pixels.
        public static float Scale(float scale, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = scale;
            n[1] = 1;
            Calls.Ask(Calls.FrameScale, n, line, false);
            return (float)n[0];
        }

        /// The quality tier the game is drawn in, by its name in the project file's
        /// `[tiers]`; null while it is drawn as the file is written.
        public static string? Tier()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = 0;
            string tier = Calls.Ask(Calls.FrameTier, n, 0, true)!;
            return tier.Length == 0 ? null : tier;
        }

        /// Draws the game in the tier `tier` of the project file from now on: its cap, its
        /// scale and what it is drawn with, all at once.
        public static string Tier(string tier, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = 1;
            return Calls.Ask(Calls.FrameTier, n, line, true, tier)!;
        }
    }
}
