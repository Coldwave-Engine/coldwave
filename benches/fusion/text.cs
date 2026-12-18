// Text built every step: a line a row for the first 64 rows, as a score table is written.
// (Fusion's step makes each longer text anew in its arena of 8 MiB.)
using System.Text;
using Coldwave;
[State] public struct Written { public int Letters; public int Mark; }
[FusionCompile]
public static class Lines
{
    public static void Step(float dt, ref Written written, BodyColumns body)
    {
        int some = body.Rows < 64 ? body.Rows : 64;
        var line = new StringBuilder();
        int mark = 17;
        for (int i = 0; i < some; i++)
        {
            line.Append("row " + i);
            line.Append(": hp " + body.Hp[i]);
            line.Append('/');
            line.Append("100");
            line.Append('\n');
        }
        string all = line.ToString();
        for (int i = 0; i < all.Length; i++) mark = mark * 31 + all[i];
        written.Letters = all.Length;
        written.Mark = mark;
    }
}
