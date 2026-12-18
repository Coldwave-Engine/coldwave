//! Handles survive script state restoration; output alone leaves the world alone.
use frost_core::{InputFrame, InputMap, SoundRequest, World};
use frost_script::ScriptHost;
fn step(host: &mut ScriptHost, world: &mut World) {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
}
#[test]
fn a_handle_is_kept_and_restored_with_methods_and_partial_updates() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    host.load(
        "test",
        r#"function step(dt)
        state.h = state.h or sound.loop("a.wav", {volume=0.3, pan=-0.5})
        state.alias = state.alias or state.h
        assert(state.h == state.alias)
        state.h:set{pitch=1.5}
        if state.stop then state.h:stop() end
    end"#,
    )
    .unwrap();
    step(&mut host, &mut world);
    let requests = host.take_sounds();
    assert!(matches!(requests[0], SoundRequest::Loop { id: 2, .. }));
    let kept = world.clone();
    let cursor = host.sound_cursor();
    step(&mut host, &mut world);
    host.take_sounds();
    world = kept;
    host.put_back(&world, "");
    host.put_sound_cursor(cursor);
    step(&mut host, &mut world);
    assert_eq!(
        host.take_sounds(),
        [SoundRequest::SetLoop { id: 2, volume: None, pitch: Some(1.5), pan: None, cutoff: None }]
    );
}
#[test]
fn loop_requests_do_not_change_the_world() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    host.load(
        "test",
        r#"function step(dt)
        local h = sound.loop("a.wav") h:set{volume=0.4} h:stop()
        music.play("b.wav", {crossfade=0.5})
    end"#,
    )
    .unwrap();
    let before = world.checksum();
    step(&mut host, &mut world);
    assert_eq!(world.checksum(), before);
}
#[test]
fn a_loop_with_times_asks_for_a_sound_that_ends_and_keeps_its_handle() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    host.load(
        "test",
        r#"function step(dt)
        state.charge = state.charge or sound.loop("a.wav", {times=1, volume=0.5})
        state.bed = state.bed or sound.loop("a.wav")
        state.charge:set{pitch=2}
        state.charge:stop()
    end"#,
    )
    .unwrap();
    step(&mut host, &mut world);
    let requests = host.take_sounds();
    let times: Vec<u32> = requests
        .iter()
        .filter_map(|request| match request {
            SoundRequest::Loop { state, .. } => Some(state.times),
            _ => None,
        })
        .collect();
    assert_eq!(times, [1, 0], "once, and a loop that goes on: {requests:?}");
    assert_eq!(
        requests[2..],
        [
            SoundRequest::SetLoop { id: 2, volume: None, pitch: Some(2.0), pan: None, cutoff: None },
            SoundRequest::StopLoop(2)
        ]
    );
}
#[test]
fn malformed_loop_options_are_refused() {
    for options in [
        "volume=2",
        "pitch=0",
        "pan=2",
        "pan=0/0",
        "pan=0, at=1",
        "typo=1",
        "times=0",
        "times=1.5",
        "times=-1",
        "times='once'",
    ] {
        let mut host = ScriptHost::new();
        assert!(host.load("test", &format!("sound.loop('a.wav', {{{options}}})")).is_err(), "{options}");
    }
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_keeps_a_loop_handle_and_restores_its_methods() {
    let mut host = frost_script::CsharpHost::new();
    host.load(
        "loops.cs",
        r#"using Coldwave;
[State] public struct State { public SoundLoop Bed; public int N; }
public static class Game {
    public static void Step(float dt, ref State s) {
        if (s.N == 0) s.Bed = Sound.Loop("a.wav", volume: 0.3, pan: -0.5);
        s.N++;
        s.Bed.Set(pitch: 1.5);
        if (s.N == 3) { s.Bed.Stop(); Music.Play("b.wav", crossfade: 0.5); }
    }
}"#,
    )
    .unwrap();
    let mut world = World::new();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert!(matches!(host.take_sounds()[0], SoundRequest::Loop { id: 3, state, .. } if state.times == 0));
    let kept = world.clone();
    let cursor = host.sound_cursor();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    host.take_sounds();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let first = host.take_sounds();
    world = kept;
    host.put_back("");
    host.put_sound_cursor(cursor);
    host.step(&mut world, 1.0 / 60.0).unwrap();
    host.take_sounds();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(host.take_sounds(), first);
}

#[test]
fn a_loop_is_started_with_a_cut_off_and_told_another_and_a_wrong_one_is_refused() {
    let mut host = ScriptHost::new();
    let mut world = World::new();
    host.load(
        "test",
        r#"function step(dt)
        state.h = state.h or sound.loop("a.wav", {cutoff=380})
        state.h:set{cutoff=2000}
        state.h:set{cutoff=0, pitch=2}
    end"#,
    )
    .unwrap();
    step(&mut host, &mut world);
    let requests = host.take_sounds();
    assert!(matches!(requests[0], SoundRequest::Loop { state, .. } if state.cutoff == 380.0));
    assert_eq!(
        requests[1..],
        [
            SoundRequest::SetLoop { id: 2, volume: None, pitch: None, pan: None, cutoff: Some(2000.0) },
            SoundRequest::SetLoop { id: 2, volume: None, pitch: Some(2.0), pan: None, cutoff: Some(0.0) },
        ]
    );
    for wrong in ["sound.loop('a.wav', {cutoff=-1})", "sound.loop('a.wav'):set{cutoff=30000}"] {
        let mut host = ScriptHost::new();
        let said = host.load("test", wrong).unwrap_err().to_string();
        assert!(said.contains("cutoff"), "{said}");
    }
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_starts_a_loop_with_a_cut_off_and_moves_it() {
    let mut host = frost_script::CsharpHost::new();
    host.load(
        "low.cs",
        r#"using Coldwave;
public static class Game {
    public static void Step(float dt) {
        var engine = Sound.Loop("a.wav", cutoff: 380);
        engine.Set(cutoff: 2000);
        engine.Set(pitch: 2);
    }
}"#,
    )
    .unwrap();
    let mut world = World::new();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let requests = host.take_sounds();
    assert!(matches!(requests[0], SoundRequest::Loop { state, .. } if state.cutoff == 380.0));
    assert_eq!(
        requests[1..],
        [
            SoundRequest::SetLoop { id: 3, volume: None, pitch: None, pan: None, cutoff: Some(2000.0) },
            SoundRequest::SetLoop { id: 3, volume: None, pitch: Some(2.0), pan: None, cutoff: None },
        ]
    );
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_refuses_nonfinite_updates_instead_of_treating_them_as_missing() {
    let mut host = frost_script::CsharpHost::new();
    host.load(
        "bad.cs",
        r#"using Coldwave;
public static class Game {
    public static void Step(float dt) { Sound.Loop("a.wav").Set(volume: double.NaN); }
}"#,
    )
    .unwrap();
    let mut world = World::new();
    host.settle(&mut world).unwrap();
    let error = host.step(&mut world, 1.0 / 60.0).unwrap_err();
    assert!(error.to_string().contains("volume"), "{error}");
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_asks_for_a_loop_with_times_as_luau_does_and_refuses_none() {
    let script = |times: &str| {
        format!(
            r#"using Coldwave;
[State] public struct State {{ public SoundLoop Charge; public int N; }}
public static class Game {{
    public static void Step(float dt, ref State s) {{
        if (s.N++ == 0) s.Charge = Sound.Loop("a.wav", volume: 0.5, times: {times});
        else s.Charge.Stop();
    }}
}}"#
        )
    };
    let mut host = frost_script::CsharpHost::new();
    host.load("once.cs", &script("1")).unwrap();
    let mut world = World::new();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let asked = host.take_sounds();
    assert!(
        matches!(&asked[..], [SoundRequest::Loop { id: 3, state, .. }] if state.times == 1 && state.volume == 0.5),
        "{asked:?}"
    );
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(host.take_sounds(), [SoundRequest::StopLoop(3)]);

    let mut host = frost_script::CsharpHost::new();
    host.load("none.cs", &script("0")).unwrap();
    let mut world = World::new();
    host.settle(&mut world).unwrap();
    let error = host.step(&mut world, 1.0 / 60.0).unwrap_err();
    assert!(error.to_string().contains("`times` of 0"), "{error}");
}
