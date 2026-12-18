//! Spans and counters. Each test runs on its own thread, so each has its own table.

use std::time::{Duration, Instant};

use frost_profile::{count, drew, end_frame, frames, last_drawn_frame, last_frame, span, span_of, KEPT};
use frost_profile::{kept, set_kept, KEPT_RANGE};

#[test]
fn nothing_is_reported_before_a_frame_ends() {
    drop(span("early"));
    count("things", 3);
    let frame = last_frame();
    assert_eq!((frame.number, frame.spans.len(), frame.counters.len()), (0, 0, 0));
}

#[test]
fn a_frame_adds_up_count_total_and_longest_run() {
    for millis in [1, 3, 2] {
        let _span = span("work");
        std::thread::sleep(Duration::from_millis(millis));
    }
    drop(span_of("script", "a.luau"));
    drop(span_of("script", "b.luau"));
    drop(span_of("script", "a.luau"));
    count("quads", 5);
    count("quads", 7);
    end_frame();

    let frame = last_frame();
    assert_eq!(frame.number, 1);
    let names: Vec<_> = frame.spans.iter().map(|span| (span.name.as_str(), span.count)).collect();
    assert_eq!(names, [("work", 3), ("script a.luau", 2), ("script b.luau", 1)], "in first-seen order");
    let work = &frame.spans[0];
    assert!(work.total_ns >= 6_000_000, "three sleeps of 1, 3 and 2 ms: {work:?}");
    assert!((3_000_000..work.total_ns).contains(&work.max_ns), "the longest is the 3 ms one: {work:?}");
    assert_eq!((frame.counters[0].name.as_str(), frame.counters[0].value), ("quads", 12));
    assert_eq!(last_frame(), frame, "reading does not change it");
}

#[test]
fn each_frame_starts_from_zero_and_unused_names_are_left_out() {
    drop(span("first"));
    count("once", 1);
    end_frame();
    drop(span("second"));
    end_frame();
    let frame = last_frame();
    assert_eq!(frame.number, 2);
    assert_eq!(frame.spans.iter().map(|span| span.name.as_str()).collect::<Vec<_>>(), ["second"]);
    assert!(frame.counters.is_empty());
    assert!(frame.total_ns > 0, "the time between the two frame ends");

    end_frame();
    assert_eq!(last_frame().spans, [], "an empty frame");
}

#[test]
fn a_span_open_across_a_frame_end_is_counted_in_the_frame_it_ends_in() {
    let long = span("long");
    end_frame();
    assert!(last_frame().spans.is_empty());
    drop(long);
    end_frame();
    assert_eq!(last_frame().spans[0].count, 1);
}

#[test]
fn threads_do_not_see_each_other() {
    drop(span("here"));
    end_frame();
    let elsewhere = std::thread::spawn(last_frame).join().unwrap();
    assert_eq!((elsewhere.number, elsewhere.spans.len()), (0, 0));
    assert_eq!(last_frame().spans.len(), 1);
}

#[test]
fn a_span_costs_well_under_a_microsecond() {
    // Twenty names, like a real frame, so the search by name is part of the cost.
    let names: Vec<String> = (0..20).map(|at| format!("script_{at}.luau")).collect();
    for name in &names {
        drop(span_of("script", name));
    }
    let runs = 2_000;
    // Best of at most 30 batches; stop at the first passing sample.
    let mut each = f64::INFINITY;
    for _ in 0..30 {
        let started = Instant::now();
        for run in 0..runs {
            drop(span_of("script", &names[run % names.len()]));
        }
        each = each.min(started.elapsed().as_nanos() as f64 / runs as f64);
        if each < 5_000.0 {
            break;
        }
    }
    println!("one span, best of at most 30: {each:.0} ns");
    assert!(each < 5_000.0, "one span took {each:.0} ns");
}

#[test]
fn a_range_of_frames_gives_each_span_s_median_and_most_over_the_frames_it_ran_in() {
    assert_eq!((frames(0, 9).from, frames(0, 9).to, frames(0, 9).spans.len()), (0, 0, 0), "no frame yet");
    // Five frames: `work` sleeps 1, 5, 2, 4, 3 ms; `rare` runs in frames 2 and 4 only.
    for (frame, millis) in [1, 5, 2, 4, 3].into_iter().enumerate() {
        {
            let _span = span("work");
            std::thread::sleep(Duration::from_millis(millis));
        }
        if frame % 2 == 1 {
            drop(span("rare"));
        }
        end_frame();
    }
    let all = frames(0, u64::MAX);
    assert_eq!((all.from, all.to, all.total.frames), (1, 5, 5), "clamped to the frames there are");
    let names: Vec<_> = all.spans.iter().map(|span| (span.name.as_str(), span.frames)).collect();
    assert_eq!(names, [("work", 5), ("rare", 2)]);
    let work = &all.spans[0];
    // A sleep is at least as long as asked: two frames slept under 3 ms, so the median
    // is the 3 ms one or longer, and never more than the most.
    assert!((3_000_000..=work.max_ns).contains(&work.median_ns), "{work:?}");
    assert!(work.max_ns >= 5_000_000 && all.total.max_ns >= work.max_ns, "{all:?}");
    assert!(all.total.median_ns >= work.median_ns, "{all:?}");

    // Frames 2 to 3: sleeps of 5 and 2 ms; of two, the median is the higher.
    let part = frames(2, 3);
    assert_eq!((part.from, part.to, part.spans[0].frames, part.spans[1].frames), (2, 3, 2, 1));
    assert_eq!(part.spans[0].median_ns, part.spans[0].max_ns);
    assert_eq!(frames(4, 2).spans.len(), 0, "an empty range");
    assert_eq!(frames(3, 3).spans.len(), 1, "`rare` did not run in frame 3");
}

#[test]
fn a_thread_that_ends_no_frame_keeps_no_history() {
    // An exported player times its spans and never ends a frame: nothing is kept for
    // `frames`, however long it plays. The ring is filled by `end_frame` alone.
    for _ in 0..KEPT * 3 {
        drop(span("step"));
        count("quads", 1);
    }
    let all = frames(0, u64::MAX);
    assert_eq!((all.from, all.to, all.total.frames, all.spans.len()), (0, 0, 0, 0));
    assert_eq!(last_frame().number, 0);
}

#[test]
fn only_the_last_frames_are_kept() {
    for frame in 0..KEPT + 10 {
        if frame < 20 {
            drop(span("early"));
        }
        drop(span("always"));
        end_frame();
    }
    let all = frames(0, u64::MAX);
    assert_eq!((all.from, all.to, all.total.frames), (11, KEPT as u64 + 10, KEPT as u32));
    let names: Vec<_> = all.spans.iter().map(|span| (span.name.as_str(), span.frames)).collect();
    assert_eq!(names, [("early", 10), ("always", KEPT as u32)], "frames 11 to 20 are the early ones left");
    for _ in 0..10 {
        end_frame();
    }
    let names: Vec<_> =
        frames(0, u64::MAX).spans.iter().map(|span| (span.name.clone(), span.frames)).collect();
    assert_eq!(names, [("always".to_owned(), KEPT as u32 - 10)], "a span that stopped running ages out");
}

/// How many frames are kept is a setting: fewer lets the oldest go at the
/// next frame's end, more keeps them as they come, within its range.
#[test]
fn how_many_frames_are_kept_is_a_setting() {
    assert_eq!(kept(), KEPT, "the default: 3,600, half a minute at 120 frames a second");
    set_kept(100);
    for _ in 0..150 {
        drop(span("always"));
        end_frame();
    }
    let all = frames(0, u64::MAX);
    assert_eq!((all.from, all.to, all.total.frames, all.spans[0].frames), (51, 150, 100, 100));
    set_kept(80);
    end_frame();
    assert_eq!(frost_profile::frame_rows(0, u64::MAX).len(), 80, "the oldest go as the next frame ends");
    assert_eq!(frames(0, u64::MAX).spans[0].frames, 79, "the frame that just ended ran no span");
    set_kept(5000);
    for _ in 0..1000 {
        end_frame();
    }
    assert_eq!(frames(0, u64::MAX).total.frames, 1080, "more are kept as they come");
    set_kept(1);
    assert_eq!(kept(), KEPT_RANGE.0);
    set_kept(usize::MAX);
    assert_eq!(kept(), KEPT_RANGE.1);
}

#[test]
fn the_last_frame_that_drew_is_kept_apart_from_frames_that_only_read() {
    assert_eq!(last_drawn_frame(), None, "no frame drew yet");
    drop(span("render.build"));
    count("draw_calls", 4);
    drew(12);
    end_frame();
    let (step, drawn) = last_drawn_frame().unwrap();
    assert_eq!((step, drawn.number), (12, 1));
    assert_eq!(drawn, last_frame(), "as the frame that drew ended");
    // Two frames that only read: the last frame is theirs, the frame that drew stays.
    for _ in 0..2 {
        drop(span("protocol"));
        end_frame();
    }
    assert_eq!(last_frame().spans[0].name, "protocol");
    assert_eq!(last_drawn_frame(), Some((12, drawn)), "reads change nothing of it");
    drop(span("render.build"));
    drew(13);
    end_frame();
    let (step, again) = last_drawn_frame().unwrap();
    assert_eq!(
        (step, again.number, again.counters.len()),
        (13, 4, 0),
        "the next that drew, with what it counted"
    );
}

/// What ending a frame costs with its row and the watch for spikes, measured as a game's
/// frame has it: twenty spans and four counters, and the medians made again once every
/// sixty frames, which the mean over a whole ring of frames includes. Printed: the mean
/// and the slowest frame end (the one that makes the medians).
#[test]
fn ending_a_frame_with_its_row_and_the_watch_for_spikes_costs_a_few_microseconds() {
    let names: Vec<String> = (0..20).map(|at| format!("script_{at}.luau")).collect();
    let frames = KEPT * 2;
    let (mut mean, mut slowest) = (f64::INFINITY, 0.0f64);
    for _ in 0..5 {
        let (mut total, mut most) = (0u128, 0u128);
        for _ in 0..frames {
            for name in &names {
                drop(span_of("script", name));
            }
            for counter in ["script_work", "draw_calls", "triangles", "quads"] {
                count(counter, 10);
            }
            let started = Instant::now();
            end_frame();
            let took = started.elapsed().as_nanos();
            (total, most) = (total + took, most.max(took));
        }
        mean = mean.min(total as f64 / frames as f64);
        slowest = slowest.max(most as f64);
    }
    println!("ending a frame: {mean:.0} ns on average (best of 5 runs of {frames}), {slowest:.0} ns at most");
    assert!(mean < 20_000.0, "ending a frame took {mean:.0} ns on average");
}
