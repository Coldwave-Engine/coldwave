//! Where the time of a frame goes, and of each step.

use super::*;

pub(super) const PROFILE_FRAME: Command = Command {
    name: "profile.frame",
    summary: "Use to inspect costs and counters of the last drawn frame or a kept slow step when diagnosing a spike.",
    about: "Returns the timed spans and counters of the last finished frame that drew a picture, and which step it was of: a request that only reads draws none and changes nothing of the answer. With step, where that step's time went as it was played, as profile.steps tells a step, with recorded.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional(
        "step",
        Kind::Integer,
        "A step, 1 or more: its record as profile.steps gives one in worst, from the time it was played (recorded true) while that is kept, as it is for the last 3,600 step numbers and for the 16 slowest steps of the run however old; else as the engine last played it again, or its time alone (recorded false). Left out: the last frame that drew.",
    )],
    result: &[
        crate::next::NEXT,
        field(
            "frame",
            Kind::Integer,
            "How many frames had finished when it did. With a window a frame is one picture; without one, one request. 0 before a frame drew. Without step.",
        ),
        field("step", Kind::Integer, "The step the picture was of: null before a frame drew. With step, the step asked."),
        field("total_ms", Kind::Number, "How long the frame lasted, from the end of the one before. Without step."),
        field("spans", Kind::Records, "One {name, count, total_ms, max_ms} per span that ran in the frame. With step, one {name, ms, count, parent, at} per place a span ran in the step, as profile.steps gives them, or null when none is kept."),
        field("counters", Kind::Records, "One {name, value} per counter that was added to in the frame. With step, an object of the step's counters, as profile.steps gives them, or null."),
        field("recorded", Kind::Scalar, "With step: true when spans and counters are as the step was played, false when they are of the engine playing it again or none are kept."),
        field("ms", Kind::Number, "With step: the time inside the step, as profile.steps gives it, or null when nothing of it is kept."),
        field("stopped", Kind::Scalar, "With step: as profile.steps gives it."),
        field("replayed", Kind::Scalar, "With step: as profile.steps gives it."),
        field("why", Kind::Scalar, "Why nothing is told, when nothing is: no frame has ended, no frame drew a picture (a session with no window draws only when asked: frame.capture), or, with step, the step has not been played, is not kept, or keeps only its time. null otherwise."),
        field("note", Kind::Scalar, "With step: when its numbers are of the engine playing it again on the way to another (game.seek, blame.on), says that its time is of that replay and not wall time as played. null otherwise."),
        field("gpu", Kind::Record, "Without step: what the graphics card took for the frame's work, {total_ms, passes, overlapped}, from the beginning of its first pass to the end of its last, and each pass {name, ms}: what the pass added, from its beginning or the end of the passes before it, whichever is later, to its end, so the passes add up to no more than total_ms; overlapped is true when a pass began before the ones before it ended (Apple's GPUs do), when a pass's own beginning to end would also hold the earlier passes' time; null when the device has no timestamps or the times have not come back yet (they come a few frames late)."),
    ],
    run: run::profile_frame,
};

pub(super) const PROFILE_FRAMES: Command = Command {
    name: "profile.frames",
    summary: "Use to compare median and longest frame costs over a range before and after an optimisation.",
    about: "Sums up a range of finished frames: the median and the longest, for the whole frame and for each span. One slow frame does not move a median.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("from", Kind::Integer, "The first frame, as profile.frame numbers them. Left out: the oldest kept."),
        optional("to", Kind::Integer, "The last frame. Left out: the latest."),
    ],
    result: &[
        crate::next::NEXT,
        field("from", Kind::Integer, "The first frame the numbers cover: the range asked for, cut to the frames kept. 0 when there is none."),
        field("to", Kind::Integer, "The last frame they cover."),
        field("kept", Kind::Integer, "How many finished frames are kept at most: 3,600 unless the program was started with FROST_PROFILE_FRAMES=N."),
        field("median_ms", Kind::Number, "The median length of a frame in the range."),
        field("max_ms", Kind::Number, "The longest frame."),
        field(
            "spans",
            Kind::Records,
            "One {name, frames, median_ms, max_ms} per span: in how many frames of the range it ran, and the median and the most it took in one of those.",
        ),
        field("gpu", Kind::Record, "{name, frames, median_ms, max_ms} of what the graphics card took for each frame's work, over the frames whose times came back; null when none did (no timestamps on the device)."),
        field("present", Kind::Record, "{name, frames, median_ms, max_ms} of how long each picture stayed on screen, over the frames that presented one; null with no window."),
        field("missed", Kind::Integer, "How many refreshes of the display went by with no new picture in the range."),
        field("passes", Kind::Records, "One {name, frames, median_ms, max_ms} per pass the graphics card timed in the range."),
    ],
    run: query::profile_frames,
};

pub(super) const PROFILE_STEPS: Command = Command {
    name: "profile.steps",
    summary: "Use to locate slow simulation steps and inspect their stage, script and engine-call costs.",
    about: "Says what each step took, and names the slowest with where their time went: each stage, each script, and the picture drawn of the step. What a timeline shows as a cost row, and what a click on a spike asks. Every step's time is kept for an hour of steps and where it went for a minute, whether or not anybody asks, by step number: a step played again is told as it last ran, the engine playing steps again to reach another (game.seek, blame.on) never hides a step as it was played, and a game.try from a kept moment keeps nothing. Time is not part of the game: it is in no checksum and no snapshot, and differs from run to run.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("from", Kind::Integer, "The first step. Left out: 119 steps before `to`, so that the range is the last two seconds, an answer of a few kilobytes; ask for up to a minute (3,600 steps) with from, or for any length with buckets."),
        optional("to", Kind::Integer, "The last step. Left out: the step the game is at. Steps after it are of a run the game came back from: they are told, while they are kept, only when asked for."),
        optional("worst", Kind::Integer, "How many of the slowest steps of the range to name, 0 to 60. Left out: 5."),
        optional("spans", Kind::Scalar, "true to give every step of the range its spans and counters, as `worst` has them: for a range of at most 120 steps. Left out: false."),
        optional("buckets", Kind::Integer, "Cut the range into this many stretches, 1 to 2,000, as equal as whole steps allow, and give the slowest step of each in place of the list: what a cost row of a long run draws, one stretch a column. With it, `from` left out is the oldest step kept, and the range may be of any length. Left out: the steps are listed."),
        optional("totals", Kind::Scalar, "true to add up every span of the range, each place in the tree once, as far as the steps' spans are kept: what a profiler shows of a stretch of the game. Left out: false."),
    ],
    result: &[
        crate::next::NEXT,
        STEP,
        field("from", Kind::Integer, "The first step the answer covers: the range asked for, cut to the steps kept. 0 when there is none."),
        field("to", Kind::Integer, "The last step it covers."),
        field("steps", Kind::Records, "One {step, ms, replayed} per step of the range that is kept, in step order, at most 3,600: ms is the time inside the step, all its stages together, and replayed is as in worst. With spans true each is a whole record, as in worst. null with buckets."),
        field("buckets", Kind::Records, "With buckets: one {from, to, ms, step} per stretch of the range, in step order, no more of them than the range has steps: its first and last step, and its slowest step and that step's ms (of two as slow, the earlier), both null when no step of it is kept. null without buckets."),
        field("worst", Kind::Records, "The slowest steps of the range, the slowest first: one {step, ms, stopped, replayed, spans, counters} each. spans is one {name, ms, count, parent, at} per place a span ran in from the step's beginning to the next step's, count saying how many times it ran there. They are a tree: parent is the index in the same list of the span it ran inside, which comes before it, or null at the top. \"step\" is the whole step; inside it \"input\", \"ui\", \"physics\", \"scripts\", \"animation\", \"layout\" and \"events\" its stages; inside a stage what that stage does (\"physics.solve\"); inside \"scripts\" \"script NAME\", one script's part; inside that \"step()\" or \"on_scene()\", the function it called; and inside a function each engine call it made whose cost depends on the world (find, each, spawn, despawn, events, tween, library, physics.ray, physics.cast, physics.overlap and save's), added together per line that called it, and \"collect\", the steps of Luau's garbage collector (count) and what they took, which is then in no function's time (its bytes are not measured). at is where in a script a span is, as \"FILE:LINE\": the line a function starts on, and the line that made a call (a call made through pcall is at the line that handed it over); null for the rest. One name may be in many places; get, set, has and the like are not timed, and are in the time of the function that called them. What the tool did before the next step began is there too, and is no part of ms: the picture drawn of the step (such as \"render.build\" and \"gpu.submit\"; of a step drawn more than once, as a paused game is, the last picture, once) and, under frost dev, the requests answered (\"protocol\"). counters is an object of what was counted in the same time, such as draw_calls and quads when a picture was drawn (of a step drawn more than once, as a paused game is, the last picture's, not their sum), and script_work: the work the scripts did, as the Luau machine counts its calls and loop turns, the same on every machine and every run (unlike ms), so steps can be ranked by it; \"script_work NAME\" is one script's part of it. stopped is true when a debugger stopped a script in the step: the wait is in no span, so ms is what the step computed, and pictures drawn while it waited are counted in its draw spans. replayed is true when the numbers are of the engine playing the step again on the way to another (game.seek, blame.on), which draws nothing. A replay is kept over anything but the same step as it was played: a step played more than a minute ago and sought to again has its spans, and its ms, from the replay, while steps keeps the time it was played. A step older than the last 3,600 step numbers, not sought to since, keeps its time and no more (stopped, spans and counters are null), unless it is one of the 16 slowest steps the game played, which keep theirs as played for as long as the run goes on."),
        field("totals", Kind::Record, "With totals true: {from, to, steps, spans}, every span of the steps from `from` to `to` (as asked, or the defaults of the list or of buckets) whose spans are still kept, added together, each place in the tree once in the shape of a step's spans, ms and count summed. Inside step() and on_scene() it also has the script's functions, name \"function\" and at the line each begins on: ms is what the function took itself, without the functions and engine calls it made, so no caller is told its callee's time, and what is left of step() is its own. It is step()'s measured time shared out by stretches timed in every 1,024th unit of script_work, count of them: over hundreds of steps right to a few hundredths for the function that takes most, to a fifth for a small one, and left out under 64 stretches or in a page, whose clock is too coarse. A small function the compiler writes into its caller counts as the caller. from and to are the first and last step added, steps how many (0, 0 and 0 when none is kept): spans are kept for the last 3,600 step numbers. null without totals."),
        field("load", Kind::Record, "{average, cores}: the machine's one-minute load average and its processors, as profile.summary's."),
        field("note", Kind::Scalar, "What to know before trusting the slowest: how many of the steps were replayed (their ms is of the replay, not wall time), and on a busy machine (load over half the processors) that a slow step may be the machine's, with how to time it again. null when neither."),
        field("kept", Kind::Record, "What is kept: {spans, steps, bytes, bytes_per_span, bytes_per_hour}. spans is how many of the last step numbers keep where their time went, 3,600 (a minute at sixty steps a second); steps how many keep their time, 216,000 (an hour). bytes is what is held now: bytes_per_span for each span or counter that has run in a kept step, and bytes_per_hour for an hour of steps, held as the run grows. A shipped game keeps nothing."),
    ],
    run: query::profile_steps,
};

pub(super) const PROFILE_SUMMARY: Command = Command {
    name: "profile.summary",
    summary: "Use first to ask why frames are slow: what bounds them, the largest costs ranked with their script line or render pass, the work a frame does, the spikes, and what changed since the last summary.",
    about: "Sums up a range of frames for a reader: text, a few sentences that lead with what bounds the frame (the graphics card, the processor, or the display's refresh when both fit in it) and its numbers, then the largest costs a frame ranked by their share of the median frame (a span's own time, what ran inside it taken off, named FILE:LINE where it is in a script; a pass of the graphics card by its name in render.passes), the work of a median frame, the worst spike and why, and what changed by more than a fifth since the summary before. The graphics card's time is its timestamps at the beginning and end of each pass (a pass's time is what it added after the passes before it ended), read back a few frames later and never waited for; where the device has none (WebGL2, the iOS simulator) it is null and gpu_unavailable says why: no processor time stands in for it. Measured, not part of the game: it differs from run to run and is in no checksum.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("from", Kind::Integer, "The first frame, as profile.frame numbers them. Left out: 599 frames before to, so ten seconds at 60 frames a second."),
        optional("to", Kind::Integer, "The last frame. Left out: the last finished."),
    ],
    result: &[
        crate::next::NEXT,
        field("from", Kind::Integer, "The first frame summed up: the range asked, cut to the frames kept (kept). 0 when none has ended."),
        field("to", Kind::Integer, "The last frame summed up."),
        field("frames", Kind::Integer, "How many frames."),
        field("text", Kind::Text, "The summary in sentences, for a reader: what the rest says, in order of what matters."),
        field("bound", Kind::Scalar, "\"gpu\" when the graphics card's median time is the larger, \"cpu\" when the processor's is, \"vsync\" when both fit in the display's refresh and the frame waits for it; null with no frame, and on a machine with no graphics adapter, which drew none."),
        field("frame", Kind::Record, "{median_ms, p99_ms, max_ms, cpu_ms, gpu_ms, present_ms, missed, period_ms}: the frame's time, the processor's (the frame less the waits for the display, gpu.acquire and gpu.present), the graphics card's median (null without timestamps), how long a picture stayed on screen (null with no window), the refreshes of the display missed, and its period."),
        field("top", Kind::Records, "The 8 largest costs a frame, the largest first: {name, ms, share, kind, at}. kind is \"cpu\" for a span (its own time over the steps the frames ran, a frame's share) or \"gpu\" for a pass (its median); share is of the median frame; at is FILE:LINE for a span in a script, else null."),
        field("scripts", Kind::Record, "{collector_ms, functions}: what Luau's garbage collector takes a frame, and the 5 functions that take most themselves, {at, ms} each, as profile.steps' totals has them. null when the scripts ran no function long enough to be timed."),
        field("counters", Kind::Record, "{draw_calls, triangles, script_work, levels}: the median frame's work (script_work is Luau's loop turns and calls and C#'s engine calls and queued writes, csharp_work among the counters), and the levels last set, such as gpu.texture_bytes, gpu.buffer_bytes and gpu.target_bytes, what the engine asked the graphics device to hold (not what the driver holds)."),
        field("sky", Kind::Scalar, "{median_ms, max_ms, frames, worked_out}: the physical sky's processor time in the frames it ran in, and on how many of them its light was worked out again (a sky that does not change needs none); null with no physical sky."),
        field("fur", Kind::Scalar, "{tufts, drawn, things}: the tufts of hair a picture of the world as it stands now draws, in all and of the 5 things with the most, {entity, name, tufts} each, and drawn how many things have some. A tuft is a ribbon of up to eight hairs, and a coat costs by them. Worked out on the CPU: a machine with no graphics card has it too. null with no fur in the picture."),
        field("spikes", Kind::Integer, "How many kept spikes fall in the range: profile.spikes tells them."),
        field("gpu_unavailable", Kind::Scalar, "Why the graphics card's time is not known, or null when it is."),
        field("kept", Kind::Integer, "How many finished frames the profiler keeps, the most a range can cover: 3,600 unless the program was started with FROST_PROFILE_FRAMES=N (60 to 216,000), half a minute at 120 frames a second."),
        field("window", Kind::Record, "The window the frames were drawn into, as game.info's window gives it: {pixels, points, scale, vsync}; the text says it too. A frame's time is of this many pixels: a 960 by 540 window on a Retina screen draws 1920 by 1080. null with no window (pictures drawn off-screen at the frame's size)."),
        field("display", Kind::Record, "The cap and the scale the frames were drawn under, as game.info's display gives them: {fps, scale, tier}; the text says it too. A frame's time is of this cap and this scale: under a cap of 30 a median frame is 33 ms however little work it holds, and a scene at scale 0.5 draws a quarter of the pixels."),
        field("gpu_overlapped", Kind::Scalar, "true when, in a frame of the range, a pass began on the graphics card before the passes before it ended (Apple's GPUs begin a pass's vertex work during the pass before): a pass's time in top is then what it added after them, not its own beginning to end, which would hold the earlier passes' time too. false when none did; null when the card's time is not known."),
        field("load", Kind::Record, "{average, cores}: the machine's one-minute load average (null where the system does not say) and its processors. Over half as many as the processors, the text says a slow frame may be the machine's."),
    ],
    run: crate::profiling::profile_summary,
};

pub(super) const PROFILE_SPIKES: Command = Command {
    name: "profile.spikes",
    summary: "Use to find frames that were much slower than those around them, and why each was: the game doing more, the graphics card, loading, a one-off, the machine, or the display. With wait_ms it waits for the next one.",
    about: "The spikes kept, the most severe first. The profiler catches them as frames end, whether or not anybody asks: a frame is one when it takes longer than its budget and ratio times the median of the last 600 frames, when the graphics card takes longer than both for its work, or when the display skips a refresh for it (profile.watch sets the budget and the ratio; by default twice the median and one and a half refreshes). Slow frames 5 or fewer apart are one spike, of the worst of them, but one whose counted work grew is apart from those whose did not; the 32 most severe are kept, those whose counted work grew before any other, each with the rows of the 30 frames before and after it, the spans of its worst frame with each one's median, and its passes on the graphics card. Its cause is the first that fits: gpu (the card's time grew by at least half as much as the frame's; why names the pass), present (the frame kept to its budget and still missed a refresh), loading (the view ring took the time: a model's pictures on their way to the card), game_work (script_work, draw_calls or triangles grew by half or more; why names them and where the time went), one_off (a span that does not run every frame, such as a reload), cpu (a span took longer with the same work counted) or outside (nothing measured grew). whose says in a word whose time it was: game, its work; collector, Luau's garbage collector; machine, another program or the system. It is null where the numbers cannot tell the game's from the machine's (time that grew with no work counted, or far more than the work did); `frost profile summary` then plays the step again, and what comes back is the game's. A spike names the steps its frame ran; each plays again exactly, so profile.frame {step} has its parts. With wait_ms, a request with no spike past since is answered when one comes or the wait ends, as a long poll, where the game runs between requests (frost dev, frost serve with a port); on its own standard streams it is answered at once.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("since", Kind::Integer, "Only spikes that went on past this frame: the latest of an answer before, to hear only what is new. Left out: 0, every one kept."),
        optional("worst", Kind::Integer, "How many to give, 0 to 32. Left out: 3, an answer of a few kilobytes."),
        optional("wait_ms", Kind::Integer, "When no spike went on past since, wait this long for one, up to 60,000 ms. Left out: answered at once."),
    ],
    result: &[
        field("spikes", Kind::Records, "The spikes past since, the most severe first: {frame, from, until, steps, drew, total_ms, median_ms, gpu_ms, gpu_median_ms, missed, ratio, whose, again_ms, cause, why, spans, passes, counters, around}. frame is its worst frame, from and until its first and last slow one; steps [first, last] the steps that frame began and drew the step it drew a picture of; ratio how many times its median the worse of its time and its card's was; whose and cause as above; again_ms the least its steps took played again, null when they were not; why says it in a sentence; spans the 3 longest {name, at, ms, median_ms} of its frame; passes the 3 longest {name, ms, median_ms} on the graphics card (profile.frame {step} has every one); counters {script_work, draw_calls, triangles}, each [the frame's, the median]; around {from, to} the frames whose rows are kept with it."),
        field("count", Kind::Integer, "How many spikes went on past since, whether or not all are listed."),
        field("load", Kind::Record, "{average, cores}, as profile.summary's: on a busy machine the text says a spike may be the machine's."),
        field("latest", Kind::Integer, "The last frame of the latest spike kept: since for the next request."),
        field("text", Kind::Text, "How many there are, the worst and why, in a sentence or two."),
        field("rule", Kind::Record, "{ratio, budget_ms, held_to_ms}: what makes a spike, as profile.watch sets it; budget_ms null for one and a half refreshes of the display, held_to_ms the budget in milliseconds now."),
    ],
    run: crate::profiling::profile_spikes,
};

pub(super) const PROFILE_WATCH: Command = Command {
    name: "profile.watch",
    summary: "Use to set what counts as a spike: how many times the median frame, and the budget a frame must go over.",
    about: "Sets when a frame is a spike, from the next frame on: it must take longer than budget_ms and ratio times the median frame (or its graphics card's time must). Spikes kept already stay as they were caught. Changes nothing in the game.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("ratio", Kind::Number, "How many times the median, 1 or more. Left out: as it is (2 to begin with)."),
        optional("budget_ms", Kind::Number, "What a frame must take more than, in milliseconds, 0 or more: 0 leaves the ratio alone to decide; null puts back one and a half refreshes of the display. Left out: as it is."),
    ],
    result: &[
        field("ratio", Kind::Number, "The ratio now."),
        field("budget_ms", Kind::Scalar, "The budget set, or null for one and a half refreshes."),
        field("held_to_ms", Kind::Number, "The budget a frame is held to now, in milliseconds."),
    ],
    run: crate::profiling::profile_watch,
};

pub(super) const PROFILE_FLAME: Command = Command {
    name: "profile.flame",
    summary: "Use to see where a stretch of steps spends its scripts' work and its time, as flame-graph trees, and what changed against another stretch.",
    about: "Two trees of a stretch of steps, per step, the largest nodes kept with what they run inside. work: the scripts' stacks sampled by count of work (every 1,024 loop turns and calls, the unit script_work counts), the same in every run of a recording, so a diff against another stretch, or of two builds on the same steps, has no noise; each node a frame of a stack, named FILE:LINE where it was, at the line its function begins on. time: the steps' spans as profile.steps keeps them (stages, scripts, engine calls by the line that made them, the picture drawn), in milliseconds. With against, each node also says what the same place took there (by its path from the root), and the nodes that changed most are kept first. Kept for the last 3,600 step numbers, as a step's record is. Measured, not part of the game: in no checksum.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("from", Kind::Integer, "The first step. Left out: 3,599 before to, every step whose record is kept."),
        optional("to", Kind::Integer, "The last step. Left out: the step the game is at."),
        optional("against", Kind::Record, "{from, to}: another stretch to compare with, its numbers per step as well. Left out: no comparison."),
        optional("nodes", Kind::Integer, "How many of the largest nodes each tree keeps, 1 to 500, with every node they run inside. Left out: 24."),
    ],
    result: &[
        field("from", Kind::Integer, "The first step kept of the stretch, 0 when none is."),
        field("to", Kind::Integer, "The last."),
        field("steps", Kind::Integer, "How many steps of it are kept."),
        field("every", Kind::Integer, "How many units of script work a sample stands for."),
        field("work", Kind::Records, "The work tree: one {name, at, parent, total, own, was} per node kept, a parent before its children (parent the index in the same list, null at the root). total is the units of script work a step there and in what it called, own there alone; was the same place's total in against, when it is given."),
        field("time", Kind::Records, "The time tree: one {name, at, parent, total, own, was} per span kept, in milliseconds a step, as work's, with the scripts' functions as profile.steps' totals has them."),
        field("against", Kind::Record, "{from, to, steps} of the stretch compared with, or null."),
        field("text", Kind::Text, "The lines with the most work and the most time of their own, and against the other stretch what changed most, in a few sentences."),
    ],
    run: crate::flame::profile_flame,
};

pub(super) const PROFILE_AB: Command = Command {
    name: "profile.ab",
    summary: "Use to prove a change faster and the same game: two versions (the game, a copy, a folder of changes) played on the same recorded steps and compared step by step, work exactly and time as pairs.",
    about: "Plays two versions of the game on the same recorded input, each on a thread of its own: a, the game's files as on disk (left out, or \"game\"), and b, a copy ({copy: NAME}, copy.make) or a folder of changed files read over the game's ({folder: PATH}). identical says whether they play the same world at every step; where they part, only the steps before are compared. exact is the scripts' work, the same in every run: each side's total, the first step whose work differs, and the lines whose sampled work changed most. timed pairs each step's time on b with the same step's on a, each side played rounds times in alternate order (a b, b a, ...) with each step keeping its fastest round: ratio is the median of b over a, quartiles the 25th and 75th; verdict is faster when the 75th is under 1, slower when the 25th is over 1, else within_noise. With draw each step is drawn off-screen and waited for too. Measured on this machine; work and identical are the same everywhere, time is not.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("a", Kind::Record, "The first side: \"game\", {copy: NAME} or {folder: PATH}. Left out: the game."),
        optional("b", Kind::Record, "The second side, as a. Left out: the game (a check of the comparison's own noise)."),
        optional("steps", Kind::Integer, "How many recorded steps, 1 to 3,600. Left out: the replay's steps, at most 3,600."),
        optional("rounds", Kind::Integer, "How many times each side is played, 1 to 9. Left out: 3."),
        optional("draw", Kind::Scalar, "true to draw each step off-screen and wait for the graphics card. Left out: false."),
    ],
    result: &[
        field("a", Kind::Text, "The first side, named."),
        field("b", Kind::Text, "The second side, named."),
        field("steps", Kind::Integer, "The steps played."),
        field("rounds", Kind::Integer, "The rounds each side was played."),
        field("identical", Kind::Scalar, "true when both play the same world at every step."),
        field("parted_at", Kind::Scalar, "The first step whose world differs, or null."),
        field("exact", Kind::Record, "{work, first_step, lines}: [a's, b's] total script work over the steps compared, the first step whose work differs (null when none), and up to 5 {at, a, b}, the lines whose sampled work changed most."),
        field("timed", Kind::Record, "{verdict, ratio, quartiles, ms}: faster, slower or within_noise; the median of b's step time over a's; its 25th and 75th; [a's, b's] total of the fastest rounds, in milliseconds."),
        field("text", Kind::Text, "The answer in three sentences: the same game or where they part, the work, the time."),
    ],
    run: crate::ab::profile_ab,
};

pub(super) const OPTIMIZE_LEVERS: Command = Command {
    name: "optimize.levers",
    summary: "Use first when making a game faster: the changes that can lower what its profile shows, ranked, each with why, how and whether it may change the pictures.",
    about: "Ranks the levers the engine knows (crates/frost_remote/src/optimize.toml: culling and samplers, levels of detail, MSAA, ambient occlusion and bloom, shadow maps, lights past the cap, textures, a script's hot loop, physics) by how much of the median frame what each lowers takes in the last 600 frames' profile (profile.summary): its share, and a sentence saying why. picture is same when a lever cannot change a picture (optimize.try must find the game identical) and trade when it may (a quality trade for the owner). Make the change in a copy (copy.make) and ask optimize.try: only its verdict counts.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("bound", Kind::Scalar, "What bounds the frame, as profile.summary says."),
        field("levers", Kind::Records, "At most 6, the most promising first: {name, why, how, picture, score}, score the share of the median frame what it lowers takes (an estimate, to rank by)."),
        field("text", Kind::Text, "How many apply and the first, in a sentence."),
    ],
    run: crate::optimize::optimize_levers,
};

pub(super) const OPTIMIZE_TRY: Command = Command {
    name: "optimize.try",
    summary: "Use to get the engine's verdict on a change made in a copy: accepted (the same game and faster), trade (faster, pictures change) or rejected, with why. Never report a speed-up this did not give.",
    about: "Holds a copy's change to two things and says one verdict. change.test {copy, says}: the change plays the same game, differing only in the parts says names (left out: none), every shot as it was. profile.ab {b: {copy}}: the copy against the game on the same recorded steps, work exactly and time as pairs, from this engine, outside the copy the agent edits. accepted: the same game (or only what was said), every shot as it was, and faster (metric time: the 75th percentile of the per-step ratio under 1; metric work: less script work). trade: faster, with pictures that changed: a quality trade for the owner. rejected: it does not load or play, plays another game than it says, or is not faster beyond the noise.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("copy", Kind::Text, "The copy with the change, as copy.list names it; give copy or before."),
        optional("before", Kind::Record, "{folder}: the unchanged game; the served files are the change. Used by frost optimize try for the working tree."),
        optional("says", Kind::Texts, "What the change is allowed to change, as change.test's says (PART or PART@STEP). Left out: nothing: the same game."),
        optional("metric", Kind::Text, "What faster means: time (the per-step time, paired) or work (the scripts' work, exact). Left out: time."),
        optional("steps", Kind::Integer, "As profile.ab's."),
        optional("rounds", Kind::Integer, "As profile.ab's."),
        optional("draw", Kind::Scalar, "As profile.ab's: draw each step and wait for the card, to measure a change of the pictures' cost."),
    ],
    result: &[
        field("verdict", Kind::Text, "accepted, trade or rejected."),
        field("why", Kind::Text, "Why, in a sentence."),
        field("says", Kind::Texts, "What the change was allowed to change."),
        field("test", Kind::Record, "{passes, line, shots}: change.test's."),
        field("ab", Kind::Record, "{identical, work, timed}: profile.ab's."),
        field("text", Kind::Text, "The verdict, why, and profile.ab's sentences."),
    ],
    run: crate::optimize::optimize_try,
};

pub(super) const FUSION_INSPECT: Command = Command {
    name: "fusion.inspect",
    summary: "Use to ask why a game's C# is slow and what to change: each loop four rows at a time or one, why, and the change that would widen it; each call of the engine by line, with its measured cost.",
    about: "Says what Fusion makes of the game's C#, as an export compiles it (every script of a game Fusion compiles whole, else those marked [FusionCompile]), from the files as they are now, with no game stepped and nothing changed: the inspector's answer (frost fusion inspect). For each loop over a part's rows or an array: whether it goes four rows at a time or one, the first thing in the way in the author's words, and next, the change that takes that thing away. Ask, make the change, ask again: the loop says four rows at a time when the change did it. For each call of the engine a script's method makes: its line, how the module asks it, and what one costs in instructions where that was measured (the table on the optimize reference page, with its date), else \"not measured\". Only what is on a line of a script's own file is said: a library's loops and calls folded into a script are not. A game with no C# answers empty lists; a script Fusion does not compile is E0413 naming those it does. It compiles the game's C# (seconds the first time, kept after) and needs a frost with C#.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("script", Kind::Text, "Only this script, as game.info names it. Left out: every script Fusion compiles."),
        optional("method", Kind::Text, "Only this method: as an answer names it (class_method), or the method's own name (Step). Left out: every method."),
    ],
    result: &[
        field("scripts", Kind::Texts, "The scripts Fusion compiles, in the project's order."),
        field("loops", Kind::Records, "One {script, line, method, rows_at_a_time, why, next} per loop, by script and line: rows_at_a_time 4 or 1; why the verdict in a sentence (\"four rows at a time\", or \"one row at a time: \" and what is in the way); next the change that would make it four rows at a time, null when it is."),
        field("calls", Kind::Records, "One {script, line, methods, call, how, instructions, measured_on} per call of the engine, by script and line: methods every method it runs in (a method folded into two others runs in both); call as the script writes it (World.Get, Maths.Asin); how key (a World.Get read by its site's key), number, truth or text (a World.Set the module writes down), written or made (asked by its names, written in the code or a text the step made) or maths; instructions what one call costs, instructions retired by release frost (a step of 100 such calls less a step of none), from the one table the optimize reference page prints, else null; measured_on the date that table was measured, or \"not measured\"."),
        field("fast_math", Kind::Scalar, "false: no switch lets a loop's numbers differ, by rule."),
        field("text", Kind::Text, "The answer in a sentence: how many loops go four rows at a time, how many calls have a measured cost."),
    ],
    run: crate::inspect::fusion_inspect,
};
