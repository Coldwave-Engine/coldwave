// The game's first test: load it, play a second of it, and read the world.
// `dotnet test` here runs it; `frost test` runs it beside the game's recorded run.
public class GameTests
{
    [Fact]
    public void The_game_loads_and_plays_a_second()
    {
        using var game = Game.Load("game.toml");
        Assert.Equal(60, game.Step(60));
    }

    [Fact]
    public void The_same_steps_come_to_the_same_world()
    {
        using var one = Game.Load("game.toml");
        using var two = Game.Load("game.toml");
        one.Step(120);
        two.Step(120);
        Assert.Equal(one.Checksum, two.Checksum);
    }
}
