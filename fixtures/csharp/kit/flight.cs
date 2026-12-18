// A game written as code from another engine is written, on the kit (`using Coldwave.Kit;`).
// What differs from that engine is three lines: time is a clock the game keeps, a sequence
// is numbers the game keeps, and a thing is found by its name.
using Coldwave;
using Coldwave.Kit;

[State]
public struct Game
{
    public Clock Clock;
    public Sequence Launch;
    public Vector3 Target, Velocity;
    public Color Glow;
    public int Leg;
    public float Spin, Travelled;
}

public static class Flight
{
    const float Speed = 6f, Reach = 0.5f;

    static Vector3 Buoy(int leg)
    {
        float angle = leg * 137.5f * Mathf.Deg2Rad;
        return new Vector3(Mathf.Cos(angle), 0f, Mathf.Sin(angle)) * (4f + leg % 3 * 2f) + Vector3.up;
    }

    public static void OnScene(string scene, ref Game game)
    {
        game.Target = Buoy(0);
        game.Launch.Start();
    }

    public static void Step(float dt, ref Game game)
    {
        Clock Time = game.Clock.Tick(dt);
        ThingView transform = World.Find("ship"), moon = World.Find("moon");

        // The launch: hold, grow over a second, then fly; the moon hides for the third leg.
        ref Sequence launch = ref game.Launch;
        launch.Begin();
        if (launch.Do()) transform.localScale = Vector3.one * 0.1f;
        launch.WaitSeconds(0.5f, Time.deltaTime);
        if (launch.During(60)) transform.localScale = Vector3.Lerp(Vector3.one * 0.1f, Vector3.one, Mathf.SmoothStep(0f, 1f, launch.T(60)));
        launch.WaitUntil(game.Leg >= 3);
        if (launch.Do()) moon.SetActive(false);
        launch.WaitUntil(game.Leg >= 4);
        if (launch.Do()) moon.SetActive(true);
        bool flying = launch.Stage > 3 || !launch.Running;
        launch.End();

        // Towards the buoy, eased, turning to face the way it goes.
        Vector3 position = transform.position;
        if (flying)
        {
            Vector3 wanted = (game.Target - position).normalized * Speed;
            game.Velocity = Vector3.MoveTowards(game.Velocity, wanted, 40f * Time.deltaTime);
            Vector3 step = Vector3.ClampMagnitude(game.Velocity, Speed) * Time.deltaTime;
            position += step;
            game.Travelled += step.magnitude;
            if (game.Velocity.sqrMagnitude > 0.0001f)
            {
                Quaternion facing = Quaternion.LookRotation(game.Velocity, Vector3.up);
                transform.SetPositionAndRotation(position, Quaternion.Slerp(transform.rotation, facing, 6f * Time.deltaTime));
            }
            if (Vector3.Distance(position, game.Target) < Reach)
            {
                game.Leg++;
                game.Target = Buoy(game.Leg) + Random.insideUnitSphere * 0.5f;
            }
        }

        // The moon goes round the ship, in the ship's own frame.
        game.Spin = Mathf.Repeat(game.Spin + 90f * Time.deltaTime, 360f);
        moon.localPosition = Quaternion.AngleAxis(game.Spin, Vector3.up) * (Vector3.right * 3f);
        moon.localRotation = Quaternion.Euler(0f, -game.Spin, Mathf.PingPong(Time.time * 30f, 20f));

        // The lamp's colour follows how far the ship has come.
        game.Glow = Color.Lerp(game.Glow, Color.HSVToRGB(Mathf.Repeat(game.Travelled / 40f, 1f), 0.8f, 1f), 4f * Time.deltaTime);
        World.Set(World.Find("lamp"), "Rect", "color", game.Glow.ToRgb());
    }
}
