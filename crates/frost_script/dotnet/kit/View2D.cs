// The kit for code brought from another engine: one thing of a 2D game seen as an object
// with a place, a turn, a scale, a parent and a picture that is shown or hidden. This file
// is for a 2D game; `View3D.cs` is the same for one whose project file says `space = "3d"`.
//
// It is a `Thing` and nothing more: every member is the engine's own call underneath
// (`World.Get`, `World.Set`, `World.Placed`), made when the member is used. Nothing is
// cached and nothing is done each step. So the engine's rules are its rules:
//
// - A write is done when the step returns. `localPosition` and its kin read after a
//   write in the same step give what the field was when the step began (`World.Get`):
//   keep the value in a local. `position` and `rotation` are asked of the engine
//   (`World.Placed`), which answers with what the step has written so far.
// - A 2D thing has `Transform` (`x`, `y`), and a turn and a scale only when it was given
//   `Rotation = {}` and `Scale = {}`. `z` reads as 0 and is not written; a turn is about z.
// - `localPosition` is the thing's `Transform`, local to its `Parent`; `position` is in
//   the world, read through `World.Placed`. Writing `position` under a parent is refused
//   in a sentence: write `localPosition`.
// - There is no lookup of a component by its type: `World.Get(view.thing, "Health", "left")`.
// - `SetActive` shows and hides what is drawn (`Opacity.alpha`), and that is all: a
//   hidden thing still moves, collides and is found. The thing needs `Opacity = {}`.
// - `SetParent` takes the parent's name, as `Parent.of` holds it, and the thing keeps its
//   local numbers.
namespace Coldwave.Kit
{
    /// One thing of a 2D game as an object: `ThingView hero = World.Find("hero");`.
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
            readonly get => new Vector3((float)World.Get(thing, "Transform", "x"), (float)World.Get(thing, "Transform", "y"), 0f);
            set
            {
                World.Set(thing, "Transform", "x", value.x);
                World.Set(thing, "Transform", "y", value.y);
            }
        }
        /// Its turn in degrees, anticlockwise, from its parent: `Rotation.angle`.
        public float localAngle
        {
            readonly get => (float)World.Get(thing, "Rotation", "angle");
            set => World.Set(thing, "Rotation", "angle", value);
        }
        /// Its turn from its parent, which in 2D is about z.
        public Quaternion localRotation
        {
            readonly get => Quaternion.Euler(0f, 0f, localAngle);
            set => localAngle = value.eulerAngles.z;
        }
        /// `localRotation` as degrees: only z is kept.
        public Vector3 localEulerAngles
        {
            readonly get => new Vector3(0f, 0f, localAngle);
            set => localAngle = value.z;
        }
        /// How many times wider and taller it is drawn: `Scale`. z reads as 1.
        public Vector3 localScale
        {
            readonly get => new Vector3((float)World.Get(thing, "Scale", "x"), (float)World.Get(thing, "Scale", "y"), 1f);
            set
            {
                World.Set(thing, "Scale", "x", value.x);
                World.Set(thing, "Scale", "y", value.y);
            }
        }

        /// Where it is in the world, its parents' places composed.
        public Vector3 position
        {
            readonly get
            {
                Placement placed = World.Placed(thing);
                return new Vector3((float)placed.X, (float)placed.Y, 0f);
            }
            set
            {
                if (World.Has(thing, "Parent") && World.GetString(thing, "Parent", "of") != "")
                    throw new System.InvalidOperationException("a place in the world cannot be written to a 2D thing under another: write `localPosition`, which is from its parent");
                localPosition = value;
            }
        }
        /// Its turn in the world in degrees, its parents' turns composed.
        public readonly float angle => (float)World.Placed(thing).Angle;
        /// How it is turned in the world.
        public readonly Quaternion rotation => Quaternion.Euler(0f, 0f, angle);
        /// Its own +y and +x in the world.
        public readonly Vector3 up => rotation * Vector3.up;
        public readonly Vector3 right => rotation * Vector3.right;

        /// Moves it along the world's axes.
        public void Translate(Vector3 translation) => localPosition = localPosition + translation;
        /// Turns it by degrees, anticlockwise.
        public void Rotate(float degrees) => localAngle = localAngle + degrees;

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
