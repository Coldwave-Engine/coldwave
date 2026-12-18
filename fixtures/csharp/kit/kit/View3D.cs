// The kit for code brought from another engine: one thing of a 3D game seen as an object
// with a place, a turn, a scale, a parent and a picture that is shown or hidden. This file
// is for a game whose project file says `space = "3d"`; `View2D.cs` is the same for 2D.
//
// It is a `Thing` and nothing more: every member is the engine's own call underneath
// (`World.Get`, `World.Set`, `World.Place`, `World.Placed`), made when the member is used.
// Nothing is cached and nothing is done each step. So the engine's rules are its rules:
//
// - A write is done when the step returns. `localPosition` and its kin read after a
//   write in the same step give what the field was when the step began (`World.Get`):
//   keep the value in a local. `position` and `rotation` are asked of the engine
//   (`World.Placed`), which answers with what the step has written so far.
// - `localPosition`, `localRotation` and `localScale` are the thing's `Transform`, which
//   is local to its `Parent`. `position` and `rotation` are in the world: read through
//   `World.Placed`, and written through the parent's place, which is right while nothing
//   above the thing is scaled and refused in a sentence when something is.
// - There is no lookup of a component by its type. A thing's own data is its components:
//   `World.Get(view.thing, "Health", "left")`, or the columns of `Step`.
// - `SetActive` shows and hides what is drawn (`Opacity.alpha`), and that is all: a
//   hidden thing still moves, collides and is found. The thing needs `Opacity = {}`.
// - `SetParent` takes the parent's name, as `Parent.of` holds it, and the thing keeps its
//   local numbers: it moves with its new parent, as `SetParent(p, false)` elsewhere.
namespace Coldwave.Kit
{
    /// Which frame a move or a turn is given in.
    public enum Space { World, Self }

    /// One thing of a 3D game as an object: `ThingView hero = World.Find("hero");`.
    public struct ThingView
    {
        /// The thing itself, for the engine's own calls.
        public Thing thing;

        public ThingView(Thing thing) { this.thing = thing; }
        public static implicit operator ThingView(Thing thing) => new ThingView(thing);
        public static implicit operator Thing(ThingView view) => view.thing;

        /// Whether the thing is in the world with a place.
        public readonly bool exists => World.Has(thing, "Transform");

        /// Where it is from its parent, or in the world when it has none.
        public Vector3 localPosition
        {
            readonly get => new Vector3((float)World.Get(thing, "Transform", "x"), (float)World.Get(thing, "Transform", "y"), (float)World.Get(thing, "Transform", "z"));
            set
            {
                World.Set(thing, "Transform", "x", value.x);
                World.Set(thing, "Transform", "y", value.y);
                World.Set(thing, "Transform", "z", value.z);
            }
        }
        /// How it is turned from its parent, or in the world when it has none.
        public Quaternion localRotation
        {
            readonly get => new Quaternion((float)World.Get(thing, "Transform", "qx"), (float)World.Get(thing, "Transform", "qy"), (float)World.Get(thing, "Transform", "qz"), (float)World.Get(thing, "Transform", "qw"));
            set
            {
                World.Set(thing, "Transform", "qx", value.x);
                World.Set(thing, "Transform", "qy", value.y);
                World.Set(thing, "Transform", "qz", value.z);
                World.Set(thing, "Transform", "qw", value.w);
            }
        }
        /// How many times larger it is along each of its own axes.
        public Vector3 localScale
        {
            readonly get => new Vector3((float)World.Get(thing, "Transform", "sx"), (float)World.Get(thing, "Transform", "sy"), (float)World.Get(thing, "Transform", "sz"));
            set
            {
                World.Set(thing, "Transform", "sx", value.x);
                World.Set(thing, "Transform", "sy", value.y);
                World.Set(thing, "Transform", "sz", value.z);
            }
        }
        /// `localRotation` as degrees about x, y and z.
        public Vector3 localEulerAngles
        {
            readonly get => localRotation.eulerAngles;
            set => localRotation = Quaternion.Euler(value);
        }

        /// Where it is in the world, its parents' places composed.
        public Vector3 position
        {
            readonly get
            {
                Placement placed = World.Placed(thing);
                return new Vector3((float)placed.X, (float)placed.Y, (float)placed.Z);
            }
            set => localPosition = Above(out Vector3 at, out Quaternion turned) ? Quaternion.Inverse(turned) * (value - at) : value;
        }
        /// How it is turned in the world, its parents' turns composed.
        public Quaternion rotation
        {
            readonly get
            {
                Placement placed = World.Placed(thing);
                return new Quaternion((float)placed.Qx, (float)placed.Qy, (float)placed.Qz, (float)placed.Qw);
            }
            set => localRotation = Above(out _, out Quaternion turned) ? Quaternion.Inverse(turned) * value : value;
        }
        /// `rotation` as degrees about x, y and z.
        public Vector3 eulerAngles
        {
            readonly get => rotation.eulerAngles;
            set => rotation = Quaternion.Euler(value);
        }
        /// Its own +z, +y and +x in the world.
        public readonly Vector3 forward => rotation * Vector3.forward;
        public readonly Vector3 up => rotation * Vector3.up;
        public readonly Vector3 right => rotation * Vector3.right;

        /// Where the thing above this one is in the world, when one with a place is; and
        /// that nothing above is scaled, which a place written through it would need
        /// undone at every level.
        readonly bool Above(out Vector3 at, out Quaternion turned)
        {
            (at, turned) = (Vector3.zero, Quaternion.identity);
            Thing over = Over(thing);
            if (over.IsNone) return false;
            Placement placed = World.Placed(over);
            (at, turned) = (new Vector3((float)placed.X, (float)placed.Y, (float)placed.Z), new Quaternion((float)placed.Qx, (float)placed.Qy, (float)placed.Qz, (float)placed.Qw));
            for (int deep = 0; !over.IsNone && deep < 33; over = Over(over), deep++)
            {
                if (World.Get(over, "Transform", "sx") != 1.0 || World.Get(over, "Transform", "sy") != 1.0 || World.Get(over, "Transform", "sz") != 1.0)
                    throw new System.InvalidOperationException("a place or a turn in the world cannot be written to a thing under a scaled one: `" + World.GetString(thing, "Parent", "of") + "` or a thing above it has a scale other than 1. Write `localPosition` or `localRotation`, which are from the thing's parent");
            }
            return true;
        }
        /// The nearest thing above `under` that has a place: a group, which has none, is passed over.
        static Thing Over(Thing under)
        {
            for (int deep = 0; deep < 33 && World.Has(under, "Parent"); deep++)
            {
                string name = World.GetString(under, "Parent", "of");
                if (name == "") break;
                under = World.Find(name);
                if (World.Has(under, "Transform")) return under;
            }
            return Thing.None;
        }

        /// Writes the place and the turn in the world: one write when the thing has no parent.
        public void SetPositionAndRotation(Vector3 position, Quaternion rotation)
        {
            if (Above(out Vector3 at, out Quaternion turned))
            {
                Quaternion back = Quaternion.Inverse(turned);
                (position, rotation) = (back * (position - at), back * rotation);
            }
            SetLocalPositionAndRotation(position, rotation);
        }
        /// Writes the place and the turn from its parent in one write (`World.Place`).
        public void SetLocalPositionAndRotation(Vector3 localPosition, Quaternion localRotation)
            => World.Place(thing, localPosition.x, localPosition.y, localPosition.z, localRotation.x, localRotation.y, localRotation.z, localRotation.w);

        /// Moves it, along its own axes unless `relativeTo` is the world.
        public void Translate(Vector3 translation, Space relativeTo = Space.Self)
        {
            if (relativeTo == Space.World) position = position + translation;
            else localPosition = localPosition + localRotation * translation;
        }
        /// Turns it by degrees about x, y and z, about its own axes unless `relativeTo` is the world.
        public void Rotate(Vector3 eulers, Space relativeTo = Space.Self)
        {
            if (relativeTo == Space.World) rotation = Quaternion.Euler(eulers) * rotation;
            else localRotation = localRotation * Quaternion.Euler(eulers);
        }
        /// Turns it by `angle` degrees about `axis`, its own unless `relativeTo` is the world.
        public void Rotate(Vector3 axis, float angle, Space relativeTo = Space.Self)
        {
            if (relativeTo == Space.World) rotation = Quaternion.AngleAxis(angle, axis) * rotation;
            else localRotation = localRotation * Quaternion.AngleAxis(angle, axis);
        }
        /// Turns its front (+z) towards a place in the world, its top towards +y.
        public void LookAt(Vector3 worldPosition) => rotation = Quaternion.LookRotation(worldPosition - position);

        /// A place given from this thing, in the world: right while nothing above it is scaled.
        public readonly Vector3 TransformPoint(Vector3 point) => position + rotation * Vector3.Scale(localScale, point);
        /// A place in the world, given from this thing: right while nothing above it is scaled.
        public readonly Vector3 InverseTransformPoint(Vector3 point)
        {
            Vector3 from = Quaternion.Inverse(rotation) * (point - position), scale = localScale;
            return new Vector3(from.x / scale.x, from.y / scale.y, from.z / scale.z);
        }
        /// A direction given from this thing, in the world.
        public readonly Vector3 TransformDirection(Vector3 direction) => rotation * direction;
        /// A direction in the world, given from this thing.
        public readonly Vector3 InverseTransformDirection(Vector3 direction) => Quaternion.Inverse(rotation) * direction;

        /// The thing it is under, by `Parent.of`; no thing when it is under none.
        public readonly ThingView parent
        {
            get
            {
                if (!World.Has(thing, "Parent")) return Thing.None;
                string name = World.GetString(thing, "Parent", "of");
                return name == "" ? Thing.None : World.Find(name);
            }
        }
        /// Puts it under the thing of that name, or under nothing for "". It keeps its
        /// local numbers. The thing needs `Parent = {}` from its scene or its spawn.
        public void SetParent(string name) => World.Set(thing, "Parent", "of", name);

        /// Whether what it draws is shown: its `Opacity.alpha` is above nothing.
        public readonly bool activeSelf => World.Get(thing, "Opacity", "alpha") > 0.0;
        /// Shows or hides what it draws, by writing `Opacity.alpha` 1 or 0. It still moves,
        /// collides and is found. The thing needs `Opacity = {}`.
        public void SetActive(bool value) => World.Set(thing, "Opacity", "alpha", value ? 1.0 : 0.0);
    }
}
