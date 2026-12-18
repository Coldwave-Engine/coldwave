// The bytes of a number's bits, and a `Half`'s bits, by the engine's rule (`NumberBits.cs`;
// docs/fusion-native.md, "Reading the bits"): `BitConverter`'s methods of the same names are pointed
// here at every call of a game's on .NET's routes (`Handles.cs`, `Redirects`). Fusion has no
// `byte` and no `Half`, and refuses them for that.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// `BitConverter`'s bytes of a number, and its bits of a `Half`, by the engine's rule.
    public static class NumberBytes
    {
        /// The one not-a-number of a `Half`: quiet and positive.
        public const short Half = 0x7E00;

        public static short HalfToInt16Bits(System.Half value) => System.Half.IsNaN(value) ? Half : System.BitConverter.HalfToInt16Bits(value);
        public static ushort HalfToUInt16Bits(System.Half value) => (ushort)HalfToInt16Bits(value);
        // Least byte first, as `BitConverter`'s are on every machine the engine runs on.
        public static byte[] GetBytes(float value) => System.BitConverter.GetBytes(NumberBits.SingleToInt32Bits(value));
        public static byte[] GetBytes(double value) => System.BitConverter.GetBytes(NumberBits.DoubleToInt64Bits(value));
        public static byte[] GetBytes(System.Half value) => System.BitConverter.GetBytes(HalfToInt16Bits(value));
        public static bool TryWriteBytes(System.Span<byte> destination, float value) => System.BitConverter.TryWriteBytes(destination, NumberBits.SingleToInt32Bits(value));
        public static bool TryWriteBytes(System.Span<byte> destination, double value) => System.BitConverter.TryWriteBytes(destination, NumberBits.DoubleToInt64Bits(value));
        public static bool TryWriteBytes(System.Span<byte> destination, System.Half value) => System.BitConverter.TryWriteBytes(destination, HalfToInt16Bits(value));
    }
}
