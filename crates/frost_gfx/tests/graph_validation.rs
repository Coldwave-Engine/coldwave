//! Graphs refused before a graphics device is opened.
use frost_gfx::graph::{Graph, Size};

#[test]
fn depth_and_colour_attachments_must_have_the_same_size() {
    let mut graph = Graph::implicit_3d();
    graph.targets[0].size = Size::Divided(2);
    let error = graph.compile().expect_err("unequal attachments cannot be drawn").to_string();
    assert!(error.contains("meshes") && error.contains("same size"), "{error}");
}

#[test]
fn only_effects_may_read_targets() {
    let mut graph = Graph::implicit_3d();
    graph.passes[1].read.push("depth".into());
    let error = graph.compile().unwrap_err().to_string();
    assert!(error.contains("only an effect"), "{error}");
}

#[test]
fn bright_refuses_a_threshold_that_divides_by_zero_in_an_eight_bit_graph() {
    let graph = Graph::implicit().bloomed(1.0, 1.0, true);
    let error = graph.compile().expect_err("bright divides by one minus threshold").to_string();
    assert!(error.contains("bright") && error.contains("threshold"), "{error}");
}

#[test]
fn nonfinite_effect_numbers_are_refused_before_drawing() {
    let graph = Graph::implicit().bloomed(0.6, f32::NAN, true);
    assert!(graph.compile().is_err());
}
