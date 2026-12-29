//! `bit32.mul` and `math.roundeven`: the two whole-number helpers the engine adds to Luau,
//! for code ported from C, C# or JavaScript (32-bit hashes, seeded generators, rounding).

use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

/// Runs `source` once and returns what it wrote into the probe's text.
fn says(source: &str) -> String {
    let mut world = World::new();
    let probe = world.declare(Schema::new("Probe").field("text", Value::Str(String::new()))).unwrap();
    let entity = world.spawn();
    world.insert(entity, probe).unwrap();
    let mut host = ScriptHost::new();
    host.load("test", source).unwrap();
    let map = InputMap::new();
    host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    match world.get(entity, probe, "text") {
        Ok(Value::Str(text)) => text,
        other => panic!("no text: {other:?}"),
    }
}

fn written(body: &str) -> String {
    says(&format!(
        r#"
        function step(dt)
            local out = {{}}
            {body}
            for _, e in each("Probe") do set(e, "Probe", "text", table.concat(out, " ")) end
        end
        "#
    ))
}

#[test]
fn bit32_mul_wraps_a_product_of_two_words_as_c_does() {
    let text = written(
        r#"
        for _, p in { {0xFFFFFFFF, 0xFFFFFFFF}, {2654435761, 2654435761}, {70001, 2654435761},
                      {0x5bd1e995, 0xFFFFFFFF}, {-1, 3}, {2.9, 3}, {0, 12345} } do
            table.insert(out, string.format("%d", bit32.mul(p[1], p[2])))
        end
        "#,
    );
    // -1 is the word 0xFFFFFFFF and 2.9 is 2, as every bit32 function takes a number.
    assert_eq!(text, "1 4293315681 4282546209 2754483819 4294967293 6 0");
}

#[test]
fn a_seeded_generator_ported_from_javascript_gives_its_first_number() {
    // mulberry32(1): JavaScript's Math.imul, here bit32.mul; its first number is 0.6270739405881613.
    let text = written(
        r#"
        local s = bit32.bor(0, 1 + 0x6D2B79F5)
        local t = bit32.mul(bit32.bxor(s, bit32.rshift(s, 15)), bit32.bor(1, s))
        t = bit32.bxor(t, bit32.bor(0, t + bit32.mul(bit32.bxor(t, bit32.rshift(t, 7)), bit32.bor(61, t))))
        table.insert(out, string.format("%.17g", bit32.bxor(t, bit32.rshift(t, 14)) / 4294967296))
        "#,
    );
    assert_eq!(text, "0.62707394058816135");
}

#[test]
fn math_roundeven_takes_halves_to_the_even_whole_number() {
    let text = written(
        r#"
        for _, x in { 0.5, 1.5, 2.5, -2.5, -0.5, 2.4999999999999996, 0.49999999999999994, 4503599627370497, 7.25, -7.75 } do
            table.insert(out, string.format("%.17g", math.roundeven(x)))
        end
        table.insert(out, string.format("%.17g", math.round(2.5)))
        "#,
    );
    // math.round is left as Luau has it: halves away from zero.
    assert_eq!(text, "0 2 2 -2 -0 2 0 4503599627370497 7 -8 3");
}

#[test]
fn vector_angle_gives_the_bits_math_atan2_gives_which_every_machine_does() {
    let text = written(
        r#"
        local off = 0
        for i = 1, 4096 do
            local a = vector.create(i * 0.37 % 5 - 2, i * 0.11 % 3 - 1, i * 0.73 % 7 - 3)
            local b = vector.create(i * 0.19 % 4 - 2, i * 0.59 % 5 - 2, i * 0.23 % 3 - 1)
            local angle = math.atan2(vector.magnitude(vector.cross(a, b)), vector.dot(a, b))
            if vector.angle(a, b) ~= angle then off += 1 end
        end
        table.insert(out, off)
        local x, y, up = vector.create(1, 0, 0), vector.create(0, 1, 0), vector.create(0, 0, 1)
        for _, angle in { vector.angle(x, y), vector.angle(x, y, up), vector.angle(y, x, up) } do
            table.insert(out, string.format("%.4f", angle))
        end
        "#,
    );
    assert_eq!(text, "0 1.5708 1.5708 -1.5708");
}
