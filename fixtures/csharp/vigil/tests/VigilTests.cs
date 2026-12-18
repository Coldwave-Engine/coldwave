// Vigil's unit tests: `dotnet test` here, or `frost test` in the game's folder.
public class VigilTests
{
    const int Title = 1, Play = 2;

    // The game waits on its title until the lamp is shone, then a night starts with three lives.
    static Game Started()
    {
        var game = Game.Load("game.toml");
        game.Step(60);
        Assert.Equal(Title, game.Kept("Mode"));
        game.Hold("shine");
        game.Step(10);
        game.Hold("shine", 0);
        game.Step(10);
        return game;
    }

    [Fact]
    public void Shining_the_lamp_starts_a_night_with_three_lives()
    {
        using var game = Started();
        Assert.Equal(Play, game.Kept("Mode"));
        Assert.Equal(3, game.Kept("Lives"));
        Assert.Equal(0, game.Kept("Score"));
    }

    [Fact]
    public void The_keeper_walks_right_and_stops_at_the_wall()
    {
        using var game = Started();
        double x = game.Kept("X");
        game.Hold("move_x", 1);
        game.Step(30);
        Assert.True(game.Kept("X") > x);
        game.Step(600);
        double wall = game.Kept("X");
        game.Step(30);
        Assert.Equal(wall, game.Kept("X"));
        Assert.True(wall <= 456);
    }
}
