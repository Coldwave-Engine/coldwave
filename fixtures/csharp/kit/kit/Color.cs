// The kit for code brought from another engine: a colour as four numbers from 0 to 1, and
// as four bytes.
//
// The engine's own colour is one whole number, `0xRRGGBB` (`Rect.color`, `Sprite.tint`,
// `Tint`), with how see-through a thing is apart, in `Opacity.alpha`. `ToRgb` and
// `FromRgb` go between the two, and say so: the alpha does not travel in the number.
namespace Coldwave.Kit
{
    /// A colour: red, green, blue and alpha, each 0 to 1.
    public struct Color : System.IEquatable<Color>
    {
        public float r, g, b, a;

        public Color(float r, float g, float b, float a) { this.r = r; this.g = g; this.b = b; this.a = a; }
        public Color(float r, float g, float b) { this.r = r; this.g = g; this.b = b; a = 1f; }

        public static Color white => new Color(1f, 1f, 1f, 1f);
        public static Color black => new Color(0f, 0f, 0f, 1f);
        /// Nothing at all: black, wholly see-through.
        public static Color clear => new Color(0f, 0f, 0f, 0f);
        public static Color red => new Color(1f, 0f, 0f, 1f);
        public static Color green => new Color(0f, 1f, 0f, 1f);
        public static Color blue => new Color(0f, 0f, 1f, 1f);
        public static Color yellow => new Color(1f, 0.92f, 0.016f, 1f);
        public static Color cyan => new Color(0f, 1f, 1f, 1f);
        public static Color magenta => new Color(1f, 0f, 1f, 1f);
        public static Color gray => new Color(0.5f, 0.5f, 0.5f, 1f);
        public static Color grey => new Color(0.5f, 0.5f, 0.5f, 1f);

        /// How bright it looks, as one number.
        public readonly float grayscale => 0.299f * r + 0.587f * g + 0.114f * b;
        /// The largest of red, green and blue.
        public readonly float maxColorComponent => Mathf.Max(r, g, b);
        /// As light adds up, from how a screen stores it (sRGB); alpha as it is.
        public readonly Color linear => new Color(Mathf.GammaToLinearSpace(r), Mathf.GammaToLinearSpace(g), Mathf.GammaToLinearSpace(b), a);
        /// As a screen stores it (sRGB), from how light adds up; alpha as it is.
        public readonly Color gamma => new Color(Mathf.LinearToGammaSpace(r), Mathf.LinearToGammaSpace(g), Mathf.LinearToGammaSpace(b), a);

        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static Color Lerp(Color a, Color b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
        /// From `a` to `b` by `t`, and on past either end.
        public static Color LerpUnclamped(Color a, Color b, float t)
            => new Color(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t);

        /// A colour from a hue, how strong it is and how bright, each 0 to 1.
        public static Color HSVToRGB(float h, float s, float v)
        {
            if (s <= 0f) return new Color(v, v, v, 1f);
            float sixth = Mathf.Repeat(h, 1f) * 6f;
            int part = (int)sixth;
            if (part > 5) part = 5;
            float within = sixth - part, low = v * (1f - s), falling = v * (1f - s * within), rising = v * (1f - s * (1f - within));
            return part switch
            {
                0 => new Color(v, rising, low, 1f),
                1 => new Color(falling, v, low, 1f),
                2 => new Color(low, v, rising, 1f),
                3 => new Color(low, falling, v, 1f),
                4 => new Color(rising, low, v, 1f),
                _ => new Color(v, low, falling, 1f),
            };
        }
        /// A colour's hue, how strong it is and how bright, each 0 to 1.
        public static void RGBToHSV(Color rgbColor, out float H, out float S, out float V)
        {
            float most = rgbColor.maxColorComponent, least = Mathf.Min(rgbColor.r, rgbColor.g, rgbColor.b), spread = most - least;
            V = most;
            S = most > 0f ? spread / most : 0f;
            if (spread <= 0f) { H = 0f; return; }
            float sixth = most == rgbColor.r ? (rgbColor.g - rgbColor.b) / spread
                : most == rgbColor.g ? 2f + (rgbColor.b - rgbColor.r) / spread
                : 4f + (rgbColor.r - rgbColor.g) / spread;
            H = Mathf.Repeat(sixth / 6f, 1f);
        }

        /// The engine's colour number, `0xRRGGBB`: each part held from 0 to 1 and rounded
        /// to 255 levels. The alpha is not in it: write `Opacity.alpha`.
        public readonly int ToRgb() => (Level(r) << 16) | (Level(g) << 8) | Level(b);
        /// From the engine's colour number, `0xRRGGBB`, with the alpha given.
        public static Color FromRgb(int rgb, float alpha = 1f)
            => new Color(((rgb >> 16) & 255) / 255f, ((rgb >> 8) & 255) / 255f, (rgb & 255) / 255f, alpha);
        internal static int Level(float part) => (int)System.MathF.Round(Mathf.Clamp01(part) * 255f);

        public static Color operator +(Color a, Color b) => new Color(a.r + b.r, a.g + b.g, a.b + b.b, a.a + b.a);
        public static Color operator -(Color a, Color b) => new Color(a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a);
        public static Color operator *(Color a, Color b) => new Color(a.r * b.r, a.g * b.g, a.b * b.b, a.a * b.a);
        public static Color operator *(Color a, float d) => new Color(a.r * d, a.g * d, a.b * d, a.a * d);
        public static Color operator *(float d, Color a) => new Color(a.r * d, a.g * d, a.b * d, a.a * d);
        public static Color operator /(Color a, float d) => new Color(a.r / d, a.g / d, a.b / d, a.a / d);
        /// As good as equal: within a hundred-thousandth.
        public static bool operator ==(Color a, Color b) => (Vector4)a == (Vector4)b;
        public static bool operator !=(Color a, Color b) => !(a == b);

        public static implicit operator Vector4(Color c) => new Vector4(c.r, c.g, c.b, c.a);
        public static implicit operator Color(Vector4 v) => new Color(v.x, v.y, v.z, v.w);

        /// Exactly equal, number for number.
        public readonly bool Equals(Color other) => r == other.r && g == other.g && b == other.b && a == other.a;
        public override readonly bool Equals(object? other) => other is Color colour && Equals(colour);
        public override readonly int GetHashCode() => ((Vector4)this).GetHashCode();
        public override readonly string ToString() => $"RGBA({r:F3}, {g:F3}, {b:F3}, {a:F3})";
    }

    /// A colour as four bytes, each 0 to 255.
    public struct Color32 : System.IEquatable<Color32>
    {
        public byte r, g, b, a;

        public Color32(byte r, byte g, byte b, byte a) { this.r = r; this.g = g; this.b = b; this.a = a; }

        /// Each part held from 0 to 1 and rounded to 255 levels.
        public static implicit operator Color32(Color c) => new Color32((byte)Color.Level(c.r), (byte)Color.Level(c.g), (byte)Color.Level(c.b), (byte)Color.Level(c.a));
        public static implicit operator Color(Color32 c) => new Color(c.r / 255f, c.g / 255f, c.b / 255f, c.a / 255f);

        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static Color32 Lerp(Color32 a, Color32 b, float t) => Color.Lerp(a, b, t);

        public readonly bool Equals(Color32 other) => r == other.r && g == other.g && b == other.b && a == other.a;
        public override readonly bool Equals(object? other) => other is Color32 colour && Equals(colour);
        public override readonly int GetHashCode() => (r << 24) | (g << 16) | (b << 8) | a;
        public override readonly string ToString() => $"RGBA({r}, {g}, {b}, {a})";
    }
}
