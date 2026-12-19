//! Synthetic durations exercise aggregation and ranking without scheduling assumptions.
use super::*;

fn finish(span: Span, ns: u64) {
    span.finish(ns);
    // finish is the same recording path Drop uses, supplied a duration instead of a clock.
    std::mem::forget(span);
}

fn measured(name: &'static str, ns: u64) {
    finish(span(name), ns);
}

fn names(times: &StepTimes) -> Vec<(&str, u32)> {
    times.spans.iter().map(|span| (span.name.as_str(), span.count)).collect()
}

fn drawn(step: u64, draws: u64, ms: u64) {
    begin_picture();
    measured("render.build", ms * 1_000_000);
    count("draw_calls", draws);
    count("quads", draws * 10);
    drew(step);
    end_frame();
}

fn picture(step: u64, draws: u64) {
    drawn(step, draws, 0);
}

#[test]
fn the_slowest_played_steps_keep_their_parts_as_played_past_the_minute() {
    // Step 2 is the slowest of the run, by the supplied time of its "physics.ray".
    for step in 1..=3 {
        begin_step(step, Run::Played);
        let outer = span("step");
        measured("physics.ray", if step == 2 { 20_000_000 } else { 1_000_000 });
        finish(outer, if step == 2 { 20_000_000 } else { 1_000_000 });
    }
    // A minute and more of quicker steps writes over step 2's record.
    for step in 4..=RECORDS as u64 + 10 {
        begin_step(step, Run::Played);
        measured("step", 1);
        measured("quick", 1);
    }
    assert_eq!(step_times(2), None, "its record of the last minute is gone");
    let kept = recorded_step(2).expect("one of the slowest, kept as it was played");
    assert_eq!(names(&kept), [("step", 1), ("physics.ray", 1)]);
    assert!(kept.of("physics.ray") == 20_000_000 && !kept.replayed, "{kept:?}");
    assert_eq!(kept.spans[1].parent, Some(0), "the ray inside the step");
    // A replay of it does not touch what was played; playing it again does.
    begin_step(2, Run::Replayed);
    measured("step", 1);
    begin_step(RECORDS as u64 + 11, Run::Played);
    assert_eq!(recorded_step(2), Some(kept));
    begin_step(2, Run::Played);
    measured("step", 1);
    begin_step(3, Run::Played);
    assert_eq!(names(&recorded_step(2).unwrap()), [("step", 1)], "played again, it is what it was this time");
    // Past the minute, only the slowest keep theirs: no more than WORST of the run.
    let older = (1..=10).filter(|&step| recorded_step(step).is_some()).count();
    assert!((1..=WORST).contains(&older), "{older} steps older than the minute kept");
}

#[test]
fn a_step_drawn_again_takes_one_pictures_time_in_its_record_its_totals_and_the_ranking() {
    // Step 1 is quick, and drawn three times, each picture taking 10 ms.
    begin_step(1, Run::Played);
    measured("step", 1);
    for _ in 0..3 {
        drawn(1, 2, 10);
    }
    // Step 2 takes 5 ms itself, and is drawn once quickly.
    begin_step(2, Run::Played);
    measured("step", 5_000_000);
    picture(2, 2);
    begin_step(3, Run::Played);
    // The picture's time is the last picture's: exactly ten milliseconds, not thirty.
    let first = step_times(1).unwrap();
    let build = first.of("render.build");
    assert_eq!(build, 10_000_000, "the last picture, not all three");
    let totals = step_totals(1, 1);
    let summed = totals.spans.iter().find(|span| span.name == "render.build").unwrap();
    assert_eq!((summed.count, summed.total_ns), (1, build), "a stretch adds each step's one picture");
    // The slowest steps are ranked by the step's own time, which no picture is part of.
    let slowest: Vec<u64> = slowest_steps(1, 2, 2).iter().map(|row| row.step).collect();
    assert_eq!(slowest, [2, 1]);
}

#[test]
fn taking_gives_what_was_measured_since_the_last_taking_and_keeps_no_frame() {
    measured("render.frame", 3_000_000);
    measured("render.frame", 1_000_000);
    count("draw_calls", 7);
    let taken = take();
    assert_eq!(taken.number, 0, "no frame is counted");
    let frame = &taken.spans[0];
    assert_eq!(
        (frame.name.as_str(), frame.count, frame.total_ns, frame.max_ns),
        ("render.frame", 2, 4_000_000, 3_000_000)
    );
    assert_eq!((taken.counters[0].name.as_str(), taken.counters[0].value), ("draw_calls", 7));
    // Measuring started again from zero, and nothing was kept for `frames`.
    measured("render.frame", 2_000_000);
    let again = take();
    assert_eq!((again.spans.len(), again.spans[0].count, again.spans[0].total_ns), (1, 1, 2_000_000));
    assert!(again.counters.is_empty(), "{:?}", again.counters);
    assert!(take().spans.is_empty());
    assert_eq!((last_frame().number, frames(0, u64::MAX).to), (0, 0));
    assert!(!keeping(), "a program that only takes is not one that keeps");
}

#[test]
fn a_picture_drawn_again_to_be_read_back_counts_once_in_its_frame_and_its_step() {
    begin_step(1, Run::Played);
    count("draw_calls", 3);
    // The picture, then the same picture again in the same frame, as a read-back draws it.
    begin_picture();
    count("draw_calls", 18);
    drew(1);
    drawing_again();
    begin_picture();
    count("draw_calls", 18);
    drew(1);
    end_frame();
    let draws = |counters: &[CounterStat]| counters.iter().find(|c| c.name == "draw_calls").map(|c| c.value);
    assert_eq!(draws(&last_frame().counters), Some(21), "the step's own 3 and one picture's 18");
    begin_step(2, Run::Played);
    assert_eq!(
        draws(&step_times(1).unwrap().counters),
        Some(21),
        "the step's record: its own and one picture"
    );
}

#[test]
fn a_silenced_thread_measures_nothing_and_keeps_no_step_until_it_speaks_again() {
    silence(true);
    begin_step(1, Run::Played);
    drop(span("step"));
    count("draw_calls", 3);
    assert!(!keeping(), "a silenced thread keeps nothing");
    let taken = take();
    assert!(taken.spans.is_empty() && taken.counters.is_empty(), "{:?}", taken.spans);
    silence(false);
    drop(span("step"));
    assert_eq!(take().spans.len(), 1);
}

#[test]
fn a_spread_says_the_median_the_99th_percentile_by_the_nearest_rank_and_the_most() {
    let of = |taken: Vec<u64>| {
        let spread = spread("frame".to_owned(), taken);
        (spread.median_ns, spread.p99_ns, spread.max_ns)
    };
    // 200 frames: the 198th is the 99th percentile, as `frost_player --measure` counts it.
    assert_eq!(of((1..=200).rev().collect()), (101, 198, 200));
    // Under a hundred frames the 99th percentile is the most.
    assert_eq!(of(vec![5, 1, 9]), (5, 9, 9));
    assert_eq!(of(Vec::new()), (0, 0, 0));
}
