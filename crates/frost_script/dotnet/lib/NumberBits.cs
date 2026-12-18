// A number's bits as the engine reads them on every route (docs/csharp.md, "A number's
// bits"): the one not-a-number's for any not-a-number, whatever sign and payload its
// processor gave it (Arm gives `0f / 0f` one sign and x86 the other, under .NET too), and
// the number's own for every other; and a number made of bits is those bits. `BitConverter`'s
// methods of the same names are pointed here at every call of a game's (`Handles.cs`,
// `Redirects`): an interceptor on .NET's routes, and Fusion compiles these.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// `BitConverter`'s reading of a `float`'s and a `double`'s bits, by the engine's rule.
    [FusionCompile]
    public static class NumberBits
    {
        /// The one not-a-number's bits: quiet and positive, what the world keeps of any.
        public const int Single = 0x7FC00000;
        public const long Double = 0x7FF8000000000000L;

        // A not-a-number is the one number that is not itself (compared with itself on purpose).
#pragma warning disable CS1718
        public static int SingleToInt32Bits(float value) => value != value ? Single : System.BitConverter.SingleToInt32Bits(value);
        public static uint SingleToUInt32Bits(float value) => (uint)SingleToInt32Bits(value);
        public static long DoubleToInt64Bits(double value) => value != value ? Double : System.BitConverter.DoubleToInt64Bits(value);
#pragma warning restore CS1718
        public static ulong DoubleToUInt64Bits(double value) => (ulong)DoubleToInt64Bits(value);
        public static float Int32BitsToSingle(int bits) => System.BitConverter.Int32BitsToSingle(bits);
        public static float UInt32BitsToSingle(uint bits) => Int32BitsToSingle((int)bits);
        public static double Int64BitsToDouble(long bits) => System.BitConverter.Int64BitsToDouble(bits);
        public static double UInt64BitsToDouble(ulong bits) => Int64BitsToDouble((long)bits);
    }
}
