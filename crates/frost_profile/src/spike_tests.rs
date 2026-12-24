//! Frame rows, GPU times and spikes, with frames of known lengths.
use super::*;

const MS: u64 = 1_000_000;

/// A frame of `ms` milliseconds: a step span with the scripts inside it, the scripts'
/// span taking `scripts_ms` of it, and `work` counted as the scripts' work.
fn frame(ms: u64, scripts_ms: u64, work: u64) {
    framed(ms, ms, scripts_ms, work);
}

/// A frame of `ms` milliseconds whose step took `step_ms` of them.
fn framed(ms: u64, step_ms: u64, scripts_ms: u64, work: u64) {
    let step = span("step");
    let scripts = span("scripts");
    scripts.finish(scripts_ms * MS);
    std::mem::forget(scripts);
    step.finish(step_ms * MS);
    std::mem::forget(step);
    count("script_work", work);
    count("draw_calls", 10);
    finish_frame(Some(ms * MS));
}

/// Enough ordinary frames for the medians to be made: 4 ms, 1 ms of scripts, 100 work.
fn settle() {
    spike_rule(Rule { ratio: 2.0, budget_ns: Some(0) });
    for _ in 0..spikes::EVERY {
        frame(4, 1, 100);
    }
}

#[test]
fn nothing_is_a_spike_before_the_first_medians_are_made() {
    spike_rule(Rule { ratio: 2.0, budget_ns: Some(0) });
    for _ in 0..10 {
        frame(4, 1, 100);
    }
    frame(40, 1, 100);
    assert!(spikes().is_empty());
}

#[test]
fn a_frame_whose_scripts_did_more_work_is_a_game_work_spike_named_by_its_deepest_span() {
    settle();
    frame(20, 17, 900);
    for _ in 0..AROUND {
        frame(4, 1, 100);
    }
    let caught = spikes();
    assert_eq!(caught.len(), 1);
    let spike = &caught[0];
    assert_eq!((spike.frame, spike.row.total_ns, spike.median_ns), (61, 20 * MS, 4 * MS));
    let verdict = spike.verdict();
    assert_eq!(verdict.cause, Cause::GameWork);
    assert_eq!(verdict.grew, vec![("script_work", 900, 100)]);
    // "step" grew 16 ms and "scripts", inside it, 16 ms: the inside one is named.
    assert_eq!(verdict.span.map(|span| (span.name, span.depth)), Some(("scripts".to_owned(), 1)));
    // The rows around it: 30 before, itself, 30 after.
    let numbers: Vec<u64> = spike.around.iter().map(|row| row.number).collect();
    assert_eq!(numbers, (31..=91).collect::<Vec<_>>());
}

/// The cause of a frame of 20 ms with nine times the scripts' work, 15 ms of it in `inside`.
fn cause_of(inside: &'static str) -> Cause {
    settle();
    let step = span("step");
    let within = span(inside);
    within.finish(15 * MS);
    std::mem::forget(within);
    step.finish(17 * MS);
    std::mem::forget(step);
    count("script_work", 900);
    count("draw_calls", 10);
    finish_frame(Some(20 * MS));
    spikes()[0].verdict().cause
}

#[test]
fn the_view_ring_s_own_spans_are_loading_ahead_of_the_game_s_work() {
    assert_eq!(cause_of("stream.upload"), Cause::Loading);
}

#[test]
fn a_script_s_call_of_the_grid_of_cells_is_the_game_s_work_not_loading() {
    assert_eq!(cause_of("stream.hold"), Cause::GameWork);
}

#[test]
fn a_frame_that_did_more_is_a_spike_apart_from_a_worse_one_beside_it_that_did_not() {
    settle();
    frame(20, 17, 900);
    frame(80, 77, 100);
    let caught = spikes();
    assert_eq!(
        caught.iter().map(|spike| (spike.frame, spike.worked())).collect::<Vec<_>>(),
        [(62, false), (61, true)]
    );
}

#[test]
fn a_one_off_that_took_next_to_nothing_of_a_slow_frame_is_not_its_cause() {
    settle();
    let step = span("step");
    let once = span("reload");
    once.finish(MS / 10);
    std::mem::forget(once);
    step.finish(4 * MS);
    std::mem::forget(step);
    count("script_work", 100);
    finish_frame(Some(200 * MS));
    let verdict = spikes()[0].verdict();
    assert_eq!((verdict.cause, spikes()[0].whose()), (Cause::Outside, Some(Whose::Machine)));
}

#[test]
fn a_span_that_took_longer_with_the_same_work_is_the_machine_not_the_game() {
    settle();
    frame(20, 17, 100);
    assert_eq!(spikes()[0].verdict().cause, Cause::Cpu);
}

#[test]
fn whose_time_a_spike_was_is_the_collector_s_the_game_s_or_the_machine_s() {
    settle();
    // 13 ms of the collector inside the scripts' 14, the game's work as ever.
    let step = span("step");
    let scripts = span("scripts");
    collected(13 * MS);
    scripts.finish(14 * MS);
    std::mem::forget(scripts);
    step.finish(17 * MS);
    std::mem::forget(step);
    count("script_work", 100);
    finish_frame(Some(20 * MS));
    let caught = spikes()[0].clone();
    assert_eq!((caught.collected(), caught.whose()), ((13 * MS, 0), Some(Whose::Collector)));
    assert!(!caught.repeats(), "a collection does not come back with the step");
}

#[test]
fn a_slow_step_played_again_is_the_game_s_when_it_is_slow_again_and_the_machine_s_when_not() {
    settle();
    begin_step(61, Run::Played);
    frame(20, 17, 100);
    let caught = || spikes()[0].clone();
    // More time and no more work counted: the numbers alone do not say.
    assert_eq!((caught().whose(), caught().repeats()), (None, true));
    spike_again(61, 5 * MS, 4 * MS);
    assert_eq!(caught().whose(), Some(Whose::Machine));
    spike_again(61, 15 * MS, 4 * MS);
    assert_eq!(caught().whose(), Some(Whose::Game));
}

#[test]
fn a_frame_whose_work_grew_stays_among_the_kept_however_many_slower_the_machine_makes() {
    settle();
    let apart = || (0..spikes::MERGE).for_each(|_| frame(4, 1, 100));
    frame(12, 9, 300);
    for _ in 0..SPIKES + 4 {
        apart();
        frame(40, 37, 100);
    }
    let caught = spikes();
    assert_eq!((caught.len(), caught.iter().filter(|spike| spike.worked()).count()), (SPIKES, 1));
    // Played again, the machine's come after it.
    let slower = caught[0].frame;
    spike_again(slower, 4 * MS, 4 * MS);
    spike_again(61, 12 * MS, 4 * MS);
    assert_eq!(spikes()[..2].iter().map(|spike| spike.frame).collect::<Vec<_>>(), [61, slower]);
}

#[test]
fn work_that_grew_as_the_time_did_is_the_game_s_and_far_less_of_it_is_not_said_to_be() {
    settle();
    frame(20, 17, 900);
    assert_eq!(spikes()[0].whose(), Some(Whose::Game));
    // Half again the work, and ten times the time.
    for _ in 0..spikes::MERGE {
        frame(4, 1, 100);
    }
    frame(40, 37, 160);
    assert_eq!((spikes()[0].verdict().cause, spikes()[0].whose()), (Cause::GameWork, None));
}

#[test]
fn a_frame_slower_with_nothing_measured_grown_is_outside_the_game() {
    settle();
    // The step took what it always takes; the frame was slow around it.
    framed(20, 4, 1, 100);
    let verdict = spikes()[0].verdict();
    assert_eq!(verdict.cause, Cause::Outside);
}

#[test]
fn the_graphics_card_s_time_arrives_late_is_filed_under_its_frame_and_makes_a_gpu_spike() {
    settle();
    for number in 1..=spikes::EVERY {
        gpu(number, 3 * MS, &[("main", 2 * MS), ("shadow.sun", MS)], false);
    }
    // Frames 61 to 120 are timed a frame late; the medians are made at 120.
    for _ in 0..spikes::EVERY {
        let submitted = frame_number();
        frame(4, 1, 100);
        gpu(submitted, 3 * MS, &[("main", 2 * MS), ("shadow.sun", MS)], false);
    }
    let submitted = frame_number();
    frame(5, 1, 100);
    assert!(spikes().is_empty(), "the CPU side was ordinary");
    gpu(submitted, 30 * MS, &[("main", 2 * MS), ("shadow.sun", 28 * MS)], false);
    let caught = spikes();
    assert_eq!(caught.len(), 1);
    assert_eq!((caught[0].frame, caught[0].row.gpu_ns), (submitted, Some(30 * MS)));
    let verdict = caught[0].verdict();
    assert_eq!(verdict.cause, Cause::Gpu);
    assert_eq!(verdict.pass, Some(("shadow.sun".to_owned(), 28 * MS, MS)));
    let numbers = frames(submitted - 9, submitted);
    assert_eq!(numbers.gpu.map(|gpu| (gpu.frames, gpu.median_ns, gpu.max_ns)), Some((10, 3 * MS, 30 * MS)));
    let passes: Vec<(String, u64)> =
        numbers.passes.iter().map(|pass| (pass.name.clone(), pass.max_ns)).collect();
    assert_eq!(passes, vec![("main".to_owned(), 2 * MS), ("shadow.sun".to_owned(), 28 * MS)]);
}

#[test]
fn slow_frames_close_together_are_one_spike_of_the_worst() {
    settle();
    frame(20, 1, 100);
    frame(4, 1, 100);
    frame(30, 1, 100);
    let caught = spikes();
    assert_eq!(caught.len(), 1);
    assert_eq!((caught[0].from, caught[0].until, caught[0].frame), (61, 63, 63));
    frame(4, 1, 100);
    for _ in 0..10 {
        frame(4, 1, 100);
    }
    frame(25, 1, 100);
    assert_eq!(spikes().len(), 2);
}

#[test]
fn a_skipped_refresh_with_processor_and_card_in_budget_is_the_present() {
    spike_rule(Rule::default());
    for _ in 0..spikes::EVERY {
        frame(4, 1, 100);
    }
    // The picture before stayed on screen for three refreshes: two were missed.
    TABLE.with_borrow_mut(|table| table.rows.present_ns = PERIOD_NS * 3);
    frame(5, 1, 100);
    let caught = spikes();
    assert_eq!(caught[0].row.missed, 2);
    assert_eq!(caught[0].verdict().cause, Cause::Present);
    assert_eq!(frames(1, 1_000).missed, 2);
}

#[test]
fn a_level_is_set_not_added_and_every_frame_shows_its_last_value() {
    level("gpu.texture_bytes", 1_000);
    level("gpu.texture_bytes", 4_000);
    end_frame();
    end_frame();
    let counted = last_frame().counters;
    assert_eq!(counted, vec![CounterStat { name: "gpu.texture_bytes".into(), value: 4_000 }]);
}

#[test]
fn a_row_names_the_steps_its_frame_began_and_drew() {
    begin_step(7, Run::Played);
    begin_step(8, Run::Played);
    begin_picture();
    drew(8);
    end_frame();
    let row = frame_rows(1, 1)[0];
    assert_eq!((row.steps, row.drew), (Some((7, 8)), Some(8)));
    end_frame();
    assert_eq!(frame_rows(2, 2)[0].steps, None);
}

#[test]
fn a_frame_that_waited_longer_for_the_card_with_its_work_the_same_is_held_up_outside() {
    settle_waiting();
    // The card's own time is what it always is; the wait for it is not.
    waited(20, 16);
    let verdict = spikes()[0].verdict();
    assert_eq!(verdict.cause, Cause::Outside);
    assert_eq!(verdict.span, None, "a wait is no work of the processor's");
    assert_eq!(verdict.waited.map(|span| (span.name, span.ns)), Some(("gpu.wait".to_owned(), 16 * MS)));
}

/// A frame of `ms` milliseconds, `wait_ms` of them waiting for the card, whose own time
/// is 1 ms.
fn waited(ms: u64, wait_ms: u64) {
    let number = frame_number();
    let step = span("step");
    step.finish(MS);
    std::mem::forget(step);
    let wait = span("gpu.wait");
    wait.finish(wait_ms * MS);
    std::mem::forget(wait);
    finish_frame(Some(ms * MS));
    gpu(number, MS, &[("main", MS)], false);
}

fn settle_waiting() {
    spike_rule(Rule { ratio: 2.0, budget_ns: Some(0) });
    for _ in 0..spikes::EVERY {
        waited(4, 2);
    }
}
