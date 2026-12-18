// The physics, as Luau's `physics.ray`, `cast`, `overlap`, `ground`, `mass`, `wheels`, `joint`,
// `impulse`, `force`, `pause` and `paused`. Each question has a 2D form and a 3D form, as
// Luau's has, and the form must be the game's: a 3D game's `Transform` has `z`. The answers
// are as of the last physics step. A push and a pause are done when the step returns.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    using System.Runtime.CompilerServices;

    /// What a ray or a moved box met first.
    public struct Hit
    {
        /// The thing whose collider it met.
        public Thing Thing;
        /// Where it met it; `Z` is 0 in 2D.
        public double X, Y, Z;
        /// The surface's direction there, pointing back at the ray; `Nz` is 0 in 2D.
        public double Nx, Ny, Nz;
        /// How far along the ray, or the move, it met it: 0 at the start, 1 at the end.
        public double Fraction;
    }

    /// Two numbers that go together: a push in 2D, or the point it is made at.
    public readonly record struct Vec2(double X, double Y);

    /// Three: a push in 3D, or the point it is made at.
    public readonly record struct Vec3(double X, double Y, double Z);

    /// One wheel of a 3D game's `Vehicle`.
    public struct Wheel
    {
        /// Its middle.
        public double X, Y, Z;
        /// How it is turned: the car's turn, then its steering, then its rolling.
        public double Qx, Qy, Qz, Qw;
        /// Whether it is on something.
        public bool Touching;
    }

    /// A 3D game's joint as the last step left it: see `physics.joint`.
    public struct JointState
    {
        /// A hinge's angle in degrees from how it was made (whole turns counted when it has no limits), or a slider's travel.
        public double At;
        /// How fast `At` changes, a second.
        public double Rate;
        /// The motor's turning force or force, in the unit of `Joint.power`.
        public double Effort;
        /// -1 held at `min`, 1 at `max`, 0 between.
        public int Limit;
        /// The force holding the body at a hinge's, a ball's or a weld's point, in the world's axes.
        public double Fx, Fy, Fz;
    }

    /// The game's physics.
    public static unsafe class Physics
    {
        /// Every layer: what a question looks at when no mask is given.
        public const int All = 0xffff;

        static Hit? Met(double* n)
        {
            if (n[0] == 0) return null;
            return new Hit { Thing = Calls.Take(n, 1), X = n[3], Y = n[4], Z = n[5], Nx = n[6], Ny = n[7], Nz = n[8], Fraction = n[9] };
        }

        /// What a line from one point to another meets first in a 2D game, or null (Luau's `physics.linecast`).
        public static Hit? Linecast(double x1, double y1, double x2, double y2, int mask = All, Thing ignore = default)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[7]) = (2, x1, y1, x2, y2, mask);
            Calls.Put(n, 8, ignore);
            Calls.Ask(Calls.PhysicsRay, n, 0, false);
            return Met(n);
        }

        /// The same in a 3D game.
        public static Hit? Linecast(double x1, double y1, double z1, double x2, double y2, double z2, int mask = All, Thing ignore = default)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]) = (3, x1, y1, z1, x2, y2, z2, mask);
            Calls.Put(n, 8, ignore);
            Calls.Ask(Calls.PhysicsRay, n, 0, false);
            return Met(n);
        }

        /// What a ray from `x, y` along `dx, dy` meets within `distance` in a 2D game, or null
        /// (Luau's `physics.raycast`): the direction need not be of length 1.
        public static Hit? Raycast(double x, double y, double dx, double dy, double distance, int mask = All, Thing ignore = default)
        {
            double k = distance / System.Math.Sqrt(dx * dx + dy * dy);
            return Linecast(x, y, x + dx * k, y + dy * k, mask, ignore);
        }

        /// The same in a 3D game.
        public static Hit? Raycast(double x, double y, double z, double dx, double dy, double dz, double distance, int mask = All, Thing ignore = default)
        {
            double k = distance / System.Math.Sqrt(dx * dx + dy * dy + dz * dz);
            return Linecast(x, y, z, x + dx * k, y + dy * k, z + dz * k, mask, ignore);
        }

        /// `Linecast`'s name before: it still works, and says the new one (W0314).
        [System.Obsolete("W0314: Physics.Ray is now Physics.Linecast")]
        public static Hit? Ray(double x1, double y1, double x2, double y2, int mask = All, Thing ignore = default, [CallerLineNumber] int line = 0)
        {
            Calls.Said("Physics.Ray", "Physics.Linecast", line);
            return Linecast(x1, y1, x2, y2, mask, ignore);
        }

        /// The same in a 3D game.
        [System.Obsolete("W0314: Physics.Ray is now Physics.Linecast")]
        public static Hit? Ray(double x1, double y1, double z1, double x2, double y2, double z2, int mask = All, Thing ignore = default, [CallerLineNumber] int line = 0)
        {
            Calls.Said("Physics.Ray", "Physics.Linecast", line);
            return Linecast(x1, y1, z1, x2, y2, z2, mask, ignore);
        }

        /// What an unturned box of `w` by `h` at `x, y`, moved by `dx, dy`, meets first in a 2D game, or null.
        public static Hit? Cast(double x, double y, double w, double h, double dx, double dy, int mask = All, Thing ignore = default)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[10]) = (2, x, y, w, h, dx, dy, mask);
            Calls.Put(n, 11, ignore);
            Calls.Ask(Calls.PhysicsCast, n, 0, false);
            return Met(n);
        }

        /// The same in a 3D game, for a box of `w`, `h` and `d`.
        public static Hit? Cast(double x, double y, double z, double w, double h, double d, double dx, double dy, double dz, int mask = All, Thing ignore = default)
            => Cast3(0, x, y, z, w, h, d, dx, dy, dz, mask, ignore);

        /// What a ball `w` across at `x, y, z`, moved by `dx, dy, dz`, meets first in a 3D game, or null (Luau's `physics.cast("sphere", ...)`).
        public static Hit? CastSphere(double x, double y, double z, double w, double dx, double dy, double dz, int mask = All, Thing ignore = default)
            => Cast3(1, x, y, z, w, w, w, dx, dy, dz, mask, ignore);

        /// What a capsule standing up, `w` across and `h` tall, at `x, y, z`, moved by `dx, dy, dz`, meets first in a 3D game, or null (Luau's `physics.cast("capsule", ...)`).
        public static Hit? CastCapsule(double x, double y, double z, double w, double h, double dx, double dy, double dz, int mask = All, Thing ignore = default)
            => Cast3(2, x, y, z, w, h, w, dx, dy, dz, mask, ignore);

        // A 3D cast of shape 0 (a box), 1 (a ball) or 2 (a capsule), sized as a `Collider` of it.
        static Hit? Cast3(int shape, double x, double y, double z, double w, double h, double d, double dx, double dy, double dz, int mask, Thing ignore)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[9], n[10]) = (3, x, y, z, w, h, d, dx, dy, dz, mask);
            Calls.Put(n, 11, ignore);
            n[13] = shape;
            Calls.Ask(Calls.PhysicsCast, n, 0, false);
            return Met(n);
        }

        static Thing[] Listed(double* n)
        {
            var found = new Thing[(int)n[0]];
            for (int at = 0; at < found.Length; at++)
            {
                n[0] = at;
                Calls.Ask(Calls.PhysicsListed, n, 0, false);
                found[at] = Calls.Take(n, 0);
            }
            return found;
        }

        /// The things whose colliders touch an unturned box of `w` by `h` at `x, y` in a 2D game, in slot order.
        public static Thing[] Overlap(double x, double y, double w, double h, int mask = All, Thing ignore = default)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[7]) = (2, x, y, w, h, mask);
            Calls.Put(n, 8, ignore);
            Calls.Ask(Calls.PhysicsOverlap, n, 0, false);
            return Listed(n);
        }

        /// The same in a 3D game, for a box of `w`, `h` and `d`.
        public static Thing[] Overlap(double x, double y, double z, double w, double h, double d, int mask = All, Thing ignore = default)
            => Overlap3(0, x, y, z, w, h, d, mask, ignore);

        /// The things whose colliders touch a ball `w` across at `x, y, z` in a 3D game, in slot order (Luau's `physics.overlap("sphere", ...)`).
        public static Thing[] OverlapSphere(double x, double y, double z, double w, int mask = All, Thing ignore = default)
            => Overlap3(1, x, y, z, w, w, w, mask, ignore);

        /// The same for a capsule standing up, `w` across and `h` tall (Luau's `physics.overlap("capsule", ...)`).
        public static Thing[] OverlapCapsule(double x, double y, double z, double w, double h, int mask = All, Thing ignore = default)
            => Overlap3(2, x, y, z, w, h, w, mask, ignore);

        // A 3D overlap of shape 0 (a box), 1 (a ball) or 2 (a capsule), sized as a `Collider` of it.
        static Thing[] Overlap3(int shape, double x, double y, double z, double w, double h, double d, int mask, Thing ignore)
        {
            double* n = stackalloc double[Calls.Room];
            (n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]) = (3, x, y, z, w, h, d, mask);
            Calls.Put(n, 8, ignore);
            n[10] = shape;
            Calls.Ask(Calls.PhysicsOverlap, n, 0, false);
            return Listed(n);
        }

        /// What a `Mover` stands on, or `Thing.None`.
        public static Thing Ground(Thing mover)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, mover);
            Calls.Ask(Calls.PhysicsGround, n, 0, false);
            return Calls.Take(n, 0);
        }

        /// A dynamic body's mass, or null for a thing that has none.
        public static double? Mass(Thing thing)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.PhysicsMass, n, 0, false);
            return n[0] != 0 ? n[1] : null;
        }

        /// A 3D game's `Vehicle`'s four wheels, front left, front right, back left, back right, or null for no car.
        public static Wheel[]? Wheels(Thing car)
        {
            double* n = stackalloc double[Calls.Room];
            var wheels = new Wheel[4];
            for (int at = 0; at < 4; at++)
            {
                Calls.Put(n, 0, car);
                n[2] = at;
                Calls.Ask(Calls.PhysicsWheel, n, 0, false);
                if (n[0] == 0) return null;
                wheels[at] = new Wheel { X = n[1], Y = n[2], Z = n[3], Qx = n[4], Qy = n[5], Qz = n[6], Qw = n[7], Touching = n[8] != 0 };
            }
            return wheels;
        }

        /// A 3D game's joint as the last step left it, or null for a thing with no joint.
        public static JointState? Joint(Thing thing)
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Put(n, 0, thing);
            Calls.Ask(Calls.PhysicsJoint, n, 0, false);
            if (n[0] == 0) return null;
            return new JointState { At = n[1], Rate = n[2], Effort = n[3], Limit = (int)n[4], Fx = n[5], Fy = n[6], Fz = n[7] };
        }

        static bool Push(int op, int form, Thing thing, double x, double y, double z, double? px, double? py, double? pz, int line)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = form;
            Calls.Put(n, 1, thing);
            if (form == 2) (n[3], n[4], n[5], n[6], n[7]) = (x, y, px.HasValue ? 1 : 0, px ?? 0, py ?? 0);
            else (n[3], n[4], n[5], n[6], n[7], n[8], n[9]) = (x, y, z, px.HasValue ? 1 : 0, px ?? 0, py ?? 0, pz ?? 0);
            Calls.Ask(op, n, line, false);
            return n[0] != 0;
        }

        // A push and the point it is made at are each a `Vec2` or a `Vec3`, not loose
        // numbers: a number could be taken for the line the call is made from, which
        // blame names, and the two forms could be taken for each other.

        /// Pushes a dynamic body at once by `push` at its middle in a 2D game, when the step returns: `Physics.Impulse(crate, new Vec2(40, 120))`. False for a thing with no dynamic body.
        public static bool Impulse(Thing thing, Vec2 push, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsImpulse, 2, thing, push.X, push.Y, 0, null, null, null, line);

        /// The same at the point `at`, which turns it.
        public static bool Impulse(Thing thing, Vec2 push, Vec2 at, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsImpulse, 2, thing, push.X, push.Y, 0, at.X, at.Y, null, line);

        /// Pushes a dynamic body at once by `push` at its middle in a 3D game.
        public static bool Impulse(Thing thing, Vec3 push, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsImpulse, 3, thing, push.X, push.Y, push.Z, null, null, null, line);

        /// The same at the point `at`, which turns it.
        public static bool Impulse(Thing thing, Vec3 push, Vec3 at, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsImpulse, 3, thing, push.X, push.Y, push.Z, at.X, at.Y, at.Z, line);

        /// Pushes a dynamic body for the length of the fixed step at its middle in a 2D game: kept up, it is a steady push.
        public static bool Force(Thing thing, Vec2 push, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsForce, 2, thing, push.X, push.Y, 0, null, null, null, line);

        /// The same at the point `at`.
        public static bool Force(Thing thing, Vec2 push, Vec2 at, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsForce, 2, thing, push.X, push.Y, 0, at.X, at.Y, null, line);

        /// The same in a 3D game.
        public static bool Force(Thing thing, Vec3 push, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsForce, 3, thing, push.X, push.Y, push.Z, null, null, null, line);

        /// The same at the point `at`.
        public static bool Force(Thing thing, Vec3 push, Vec3 at, [CallerLineNumber] int line = 0)
            => Push(Calls.PhysicsForce, 3, thing, push.X, push.Y, push.Z, at.X, at.Y, at.Z, line);

        /// Holds the simulation (true) or lets it go on (false), when the step returns.
        public static void Pause(bool on, [CallerLineNumber] int line = 0)
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = on ? 1 : 0;
            Calls.Ask(Calls.PhysicsPause, n, line, false);
        }

        /// Whether the simulation is held.
        public static bool Paused()
        {
            double* n = stackalloc double[Calls.Room];
            Calls.Ask(Calls.PhysicsPaused, n, 0, false);
            return n[0] != 0;
        }
    }
}
