// .NET's side of `text.cs`: each call as node's `heap.mjs` writes it.
public static class RunAll
{
    public static int Main()
    {
        string only = System.Environment.GetEnvironmentVariable("FROST_TEXT_CALLS") ?? "";
        foreach (string call in only.Split(' ', System.StringSplitOptions.RemoveEmptyEntries))
        {
            string[] words = call.Split(',');
            int[] given = System.Array.ConvertAll(words[1..], int.Parse);
            ulong got = words[0] switch
            {
                "grid_doubles" => Grid.Doubles(given[0], given[1], given[2]),
                "grid_wholes" => Grid.Wholes(given[0], given[1]),
                _ => Grid.Strings(given[0], given[1]),
            };
            System.Console.WriteLine($"{call} = {got}");
        }
        return 0;
    }
}
