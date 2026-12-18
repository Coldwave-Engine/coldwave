// .NET's side of `speed.cs`: what each method gives for what `speed.rs` measures it with.
using System;
public static class RunAll
{
    public static int Main()
    {
        var methods = new (string, Func<int, int, int>)[] {
            ("speed_sum", Speed.Sum), ("speed_fill", Speed.Fill), ("speed_listed", Speed.Listed),
            ("speed_each", Speed.Each), ("speed_pairs", Speed.Pairs), ("speed_grid", Speed.Grid),
            ("speed_fields", Speed.Fields), ("speed_vectors", Speed.Vectors),
            ("speed_divided", Speed.Divided), ("speed_tabled", Speed.Tabled),
            ("speed_marked", Speed.Marked),
        };
        foreach (var (name, method) in methods)
            foreach (var (n, reps) in new[] { (1000, 100), (1000, 6), (1, 1), (7, 3) })
                Console.WriteLine($"{name},{n},{reps} = {method(n, reps)}");
        return 0;
    }
}
