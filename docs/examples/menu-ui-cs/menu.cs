// The interface sends events as it is used; the script reads them in the same step.
// The menu-ui example's menu.luau, call for call. C#'s [State] struct keeps numbers and
// things, not words, so what was said stays in the "said" Text itself.
using System;
using Coldwave;

[State]
public struct Menu
{
    public double Volume;
}

public static class MenuScript
{
    static void Say(string text) => World.Set(World.Find("said"), "Text", "text", text);

    public static void OnScene(string name, ref Menu menu)
    {
        if (menu.Volume == 0) menu.Volume = 0.5;
        // Ui.Measure: how wide a text is drawn, in design units at size 1.
        var (width, _) = Ui.Measure("PLAY");
        World.Print("PLAY is " + width + " units wide");
    }

    public static void Step(float dt, ref Menu menu)
    {
        for (int at = 0; at < Events.Count("play"); at++) Say("PLAY");
        for (int at = 0; at < Events.Count("volume"); at++)
        {
            double value = Events.At("volume", at).Number;
            menu.Volume = value;
            Say("VOLUME " + Math.Floor(value * 10 + 0.5));
        }
        for (int at = 0; at < Events.Count("quality"); at++) Say("QUALITY " + Events.At("quality", at).Text);
        for (int at = 0; at < Events.Count("sound"); at++) Say(Events.At("sound", at).Number != 0 ? "SOUND ON" : "SOUND OFF");
        // The bar drains with time, to show it follows its value.
        Thing health = World.Find("health");
        World.Set(health, "Bar", "value", Math.Max(0, World.Get(health, "Bar", "value") - 0.2 * dt));
    }
}
