// A number made of other numbers, the same on every machine and with nothing kept: "a
// random number for each thing" is `Hash.Unit(seed, row)`, and it is that number again on
// the next step, in a replay and in a browser. Whole-number arithmetic that wraps, written
// out here in what Fusion compiles.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// Numbers scrambled into numbers: the same in, the same out, everywhere.
    [FusionCompile]
    public static class Hash
    {
        /// 32 scrambled bits of one whole number. A change of one bit going in changes
        /// about half of them.
        public static uint Of(int value)
        {
            uint bits = (uint)value + 0x9E3779B9u;
            bits ^= bits >> 16;
            bits *= 0x7FEB352Du;
            bits ^= bits >> 15;
            bits *= 0x846CA68Bu;
            bits ^= bits >> 16;
            return bits;
        }

        /// 32 scrambled bits of two whole numbers, in their order: `Of(1, 2)` is not `Of(2, 1)`.
        public static uint Of(int first, int second) => Of((int)(Of(first) ^ (uint)second));

        /// 32 scrambled bits of a thing: other bits for the next thing made in its slot.
        public static uint Of(Thing thing) => Of(thing.Place, thing.Uses);

        /// From 0 up to but not 1, of two whole numbers (a seed and a row, say): one of
        /// 16,777,216 values, each exact.
        public static float Unit(int seed, int row) => (int)(Of(seed, row) >> 8) * (1f / 16777216f);
    }
}
