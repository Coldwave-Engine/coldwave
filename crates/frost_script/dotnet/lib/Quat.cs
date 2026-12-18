// Turns in 3D, as Luau's `quat`: each number from the same 64-bit arithmetic on every
// machine (the engine's own, `frost_core::quat`), so a C# script and a Luau one turn alike.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// Quaternions, `(X, Y, Z, W)`; no turn is `(0, 0, 0, 1)`.
    public static unsafe class Quat
    {
        static (double X, double Y, double Z, double W) Four(int op, double* n)
        {
            Calls.Ask(op, n, 0, false);
            return (n[0], n[1], n[2], n[3]);
        }

        /// The turn of `yaw` degrees about y, then `pitch` about x, then `roll` about z.
        public static (double X, double Y, double Z, double W) Turn(double yaw, double pitch, double roll)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2]) = (yaw, pitch, roll);
            return Four(Calls.QuatTurn, n);
        }

        /// The turn that points a thing's front (+z) along a direction, keeping it upright.
        public static (double X, double Y, double Z, double W) Look(double x, double y, double z)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2]) = (x, y, z);
            return Four(Calls.QuatLook, n);
        }

        /// Turning by `b`, then by `a`, as one turn.
        public static (double X, double Y, double Z, double W) Mul((double X, double Y, double Z, double W) a, (double X, double Y, double Z, double W) b)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]) = (a.X, a.Y, a.Z, a.W, b.X, b.Y, b.Z, b.W);
            return Four(Calls.QuatMul, n);
        }

        /// The turn `t` of the way from `a` to `b`, the short way, at an even speed.
        public static (double X, double Y, double Z, double W) Slerp((double X, double Y, double Z, double W) a, (double X, double Y, double Z, double W) b, double t)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8]) = (a.X, a.Y, a.Z, a.W, b.X, b.Y, b.Z, b.W, t);
            return Four(Calls.QuatSlerp, n);
        }

        /// The vector `(x, y, z)` turned by `q`.
        public static (double X, double Y, double Z) Rotate((double X, double Y, double Z, double W) q, double x, double y, double z)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6]) = (q.X, q.Y, q.Z, q.W, x, y, z);
            Calls.Ask(Calls.QuatRotate, n, 0, false);
            return (n[0], n[1], n[2]);
        }
    }
}
