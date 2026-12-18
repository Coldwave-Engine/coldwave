// Swirl's unit tests: `dotnet test` here, or `frost test` in the game's folder.
public class SwirlTests
{
    // Each mote turns about the middle and keeps to its orbit: after a second of steps it
    // has moved, and its distance from the middle (in the circle the orbit is squashed
    // from) is what it was, to a pixel (the places are kept as floats).
    [Fact]
    public void A_mote_turns_and_keeps_its_orbit()
    {
        using var game = Game.Load("game.toml");
        game.Step(1);
        Thing mote = game.With("Mote")[0];
        double Far()
        {
            double x = game.Get(mote, "Transform", "x") - 480, y = (game.Get(mote, "Transform", "y") - 270) / 0.62;
            return Math.Sqrt(x * x + y * y);
        }
        double x0 = game.Get(mote, "Transform", "x"), far = Far();
        game.Step(60);
        Assert.NotEqual(x0, game.Get(mote, "Transform", "x"));
        Assert.Equal(far, Far(), 1.0);
    }

    // A mote with no spin stays where it is.
    [Fact]
    public void A_still_mote_stays()
    {
        using var game = Game.Load("game.toml");
        game.Step(1);
        Thing mote = game.With("Mote")[0];
        game.Set(mote, "Mote", "spin", 0);
        double x = game.Get(mote, "Transform", "x");
        game.Step(30);
        Assert.Equal(x, game.Get(mote, "Transform", "x"));
    }

    // `Swirl` is marked [FusionCompile]: played through Fusion as a web page or a
    // native export plays it, it must leave .NET's world to the bit after every step.
    [Fact]
    public void Fusion_plays_the_swirl_as_dotnet_does()
    {
        using var game = Game.Load("game.toml", fusion: true);
        game.Step(120);
    }
}
