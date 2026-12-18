// Embers' unit tests: `dotnet test` here, or `frost test` in the game's folder.
public class EmbersTests
{
    const int Title = 1, Play = 2;

    // The game waits on its title until start is pressed.
    static Game Started()
    {
        var game = Game.Load("game.toml");
        game.Step(30);
        Assert.Equal(Title, game.Kept("Mode"));
        game.Hold("start");
        game.Step(5);
        game.Hold("start", 0);
        game.Step(5);
        return game;
    }

    [Fact]
    public void Start_begins_with_no_embers_and_lives_to_spare()
    {
        using var game = Started();
        Assert.Equal(Play, game.Kept("Mode"));
        Assert.Equal(0, game.Kept("Gathered"));
        Assert.True(game.Kept("Lives") > 0);
    }

    // The hero walks where it faces: forward is away from the camera, to -z.
    [Fact]
    public void Walking_forward_takes_the_hero_away_from_the_camera()
    {
        using var game = Started();
        Thing hero = game.Find("hero");
        double z = game.Get(hero, "Transform", "z");
        game.Hold("walk", 1);
        game.Step(60);
        Assert.True(game.Get(hero, "Transform", "z") < z - 1);
    }

    // Turning changes the way the hero faces, and only that.
    [Fact]
    public void Turning_turns_the_hero_and_does_not_move_it()
    {
        using var game = Started();
        Thing hero = game.Find("hero");
        double yaw = game.Kept("Yaw"), x = game.Get(hero, "Transform", "x");
        game.Hold("turn", 1);
        game.Step(20);
        Assert.NotEqual(yaw, game.Kept("Yaw"));
        Assert.Equal(x, game.Get(hero, "Transform", "x"), 0.001);
    }
}
