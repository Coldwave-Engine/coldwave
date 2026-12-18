// .NET's side of `musl.cs`: each call as node's `statics.mjs` writes it.
using System;
public static class RunAll
{
    static void Each(string name, Func<int, int, long> method)
    {
        for (int family = 0; family < 9; family++)
            for (int block = 0; block < 4; block++)
                Console.WriteLine($"musls_{name},{family},{block} = {(ulong)method(family, block)}");
    }

    public static int Main()
    {
        Each("sin", Musls.Sin);
        Each("cos", Musls.Cos);
        Each("tan", Musls.Tan);
        Each("atan", Musls.Atan);
        Each("exp", Musls.Exp);
        Each("log", Musls.Log);
        Each("atan2", Musls.Atan2);
        Each("pow", Musls.Pow);
        Each("named", Musls.Named);
        Each("pointed", Musls.Pointed);
        Each("single", Musls.Single);
        return 0;
    }
}
