// Fusion's: what a script does as a scene starts. `OnScene` is handed the scene's name; it
// counts the scenes in what the script keeps, makes a thing under a name of the scene's and
// keeps it, finds the scene's own post and moves it, writes the name into a static field and
// prints it. Its step finds what `OnScene` made by that name, writes on the post, and every
// 17 steps loads the other scene, so `OnScene` runs again over the new scene's things.
using Coldwave;

[State]
public struct Begun
{
    public int Scenes;
    public int Steps;
    public int Named;
    public Thing Made;
}

[FusionCompile]
public static class Scenes
{
    // Kept past the scene's start: under Fusion the name is made where a static field's
    // things are, since a static field holds it.
    static string last = "";
    static int letters;

    public static void OnScene(string scene, ref Begun kept)
    {
        kept.Scenes++;
        letters += scene.Length;
        last = scene;
        kept.Named = kept.Named * 31 + scene.Length * 7 + scene[0];
        kept.Made = World.Spawn("Transform", "Mark", name: "made_" + scene + "_" + kept.Scenes);
        Thing post = World.Find("post");
        if (post.Place != 0) World.Set(post, "Transform", "x", letters + kept.Scenes * 0.5);
        if (scene != Scene.Name()) World.Print($"scenes.cs: OnScene was handed {scene} in {Scene.Name()}");
        World.Print($"scenes.cs: {scene} began, scene {kept.Scenes}");
    }

    public static void Step(float dt, ref Begun kept)
    {
        kept.Steps++;
        Thing made = World.Find("made_" + last + "_" + kept.Scenes);
        if (made.Place != 0) World.Set(made, "Mark", "n", World.Get(made, "Mark", "n") + kept.Steps);
        if (made != kept.Made) World.Print($"scenes.cs: what OnScene made is not {made.Place} at step {kept.Steps}");
        Thing post = World.Find("post");
        if (post.Place != 0) World.Set(post, "Text", "text", $"{last} {letters} {kept.Steps} {kept.Named}");
        if (kept.Steps % 17 == 0) Scene.Load(kept.Scenes % 2 == 1 ? "second.toml" : "first.toml");
    }
}
