// The ground under a point of a 3D world, as Luau's `ground.at` and the protocol's answer
// it: one engine function asked by all three.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// What `Ground.At` finds: the thing whose `Ground` is there, the surface's height, its
    /// normal (one long, up) and the weight of each of its picture layers there.
    public readonly record struct GroundAt(Thing Thing, double Height, (double X, double Y, double Z) Normal, double[] Layers);

    /// The grounds of a 3D world (`Ground` parts, height fields).
    public static unsafe class Ground
    {
        /// The ground under `x`, `z` metres: of the things with a `Ground` whose field is
        /// there, the lowest slot's; null where no ground is.
        public static GroundAt? At(double x, double z)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1]) = (x, z);
            Calls.Ask(Calls.GroundAt, n, 0, false);
            Thing thing = Calls.Take(n, 0);
            if (thing.Place == 0) return null;
            double[] layers = new double[(int)n[6]];
            for (int i = 0; i < layers.Length; i++) layers[i] = n[7 + i];
            return new GroundAt(thing, n[2], (n[3], n[4], n[5]), layers);
        }
    }
}
