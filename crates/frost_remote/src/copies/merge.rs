//! Three texts merged line by line: what a copy changed from its base (`ours`) and what
//! the game changed from the same base since (`theirs`), put together. A run of lines
//! changed on one side alone is taken from that side; the same change on both is taken
//! once; lines changed on both sides in two ways, or touching, are a clash, said by the
//! lines of each side. Every line keeps its own ending, so what neither side changed is
//! written back byte for byte. [`weave`] is the Stage's: any number of sides, none of them
//! ever a clash, the later over the earlier.

use std::ops::Range;

/// Lines changed on both sides since the base, in two ways: the lines of each side, from
/// 0, the end not included (an empty range is a place lines were taken away from).
#[derive(Debug, PartialEq)]
pub(crate) struct Clash {
    pub(crate) ours: Range<usize>,
    pub(crate) theirs: Range<usize>,
}

/// Past this many pairs of lines between a side's common start and end, the lines there
/// are one change, not matched one by one: 16 MB of table at most.
const PAIRS: usize = 1 << 22;

/// Lines `base[from..to]` of the base made `side[at..till]` by one side.
#[derive(Clone, Copy, Debug)]
struct Hunk {
    from: usize,
    to: usize,
    at: usize,
    till: usize,
}

/// How many lines were taken from one text and put into it to make the other.
pub(super) fn apart(one: &str, other: &str) -> usize {
    hunks(&lines(one), &lines(other)).iter().map(|hunk| hunk.to - hunk.from + hunk.till - hunk.at).sum()
}

/// Whether what `side` made of `base` is in the text `shown`: each run of lines it put in, and none
/// it only took away. Empty lines at a run's ends say nothing of where it is.
pub(super) fn holds(shown: &str, base: &str, side: &str) -> bool {
    fn bare<'t>(run: &[&'t str]) -> Vec<&'t str> {
        let mut run: Vec<&str> = run.iter().map(|line| line.trim_end()).collect();
        while run.last().is_some_and(|line| line.is_empty()) {
            run.pop();
        }
        let blank = run.iter().take_while(|line| line.is_empty()).count();
        run.split_off(blank)
    }
    let (was, is, there) = (lines(base), lines(side), lines(shown));
    let there: Vec<&str> = there.iter().map(|line| line.trim_end()).collect();
    let has = |run: &[&str]| run.is_empty() || there.windows(run.len()).any(|lines| lines == run);
    hunks(&was, &is).iter().all(|hunk| {
        let (gone, new) = (bare(&was[hunk.from..hunk.to]), bare(&is[hunk.at..hunk.till]));
        match new.is_empty() {
            true => gone.is_empty() || !has(&gone),
            false => has(&new),
        }
    })
}

/// A text's lines, each with its own ending.
fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// What `side` changed of `base`: runs of lines between lines both keep, in order, by
/// the longest run of lines both keep.
fn hunks(base: &[&str], side: &[&str]) -> Vec<Hunk> {
    let first = base.iter().zip(side).take_while(|(a, b)| a == b).count();
    let most = base.len().min(side.len()) - first;
    let last = base.iter().rev().zip(side.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let (was, is) = (&base[first..base.len() - last], &side[first..side.len() - last]);
    // The lines both keep, as pairs (in the base, in the side), from the start.
    let mut kept = Vec::new();
    if !was.is_empty() && !is.is_empty() && was.len().saturating_mul(is.len()) <= PAIRS {
        let width = is.len() + 1;
        // longest[i * width + j]: the longest run both keep of was[i..] and is[j..].
        let mut longest = vec![0u32; (was.len() + 1) * width];
        for i in (0..was.len()).rev() {
            for j in (0..is.len()).rev() {
                longest[i * width + j] = match was[i] == is[j] {
                    true => longest[(i + 1) * width + j + 1] + 1,
                    false => longest[(i + 1) * width + j].max(longest[i * width + j + 1]),
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < was.len() && j < is.len() {
            if was[i] == is[j] {
                kept.push((first + i, first + j));
                (i, j) = (i + 1, j + 1);
            } else if longest[(i + 1) * width + j] >= longest[i * width + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    kept.push((base.len() - last, side.len() - last));
    let mut found = Vec::new();
    let (mut from, mut at) = (first, first);
    for (to, till) in kept {
        if to > from || till > at {
            found.push(Hunk { from, to, at, till });
        }
        (from, at) = (to + 1, till + 1);
    }
    found
}

/// `base` with the changes `ours` and `theirs` each made to it, or every clash between
/// them.
pub(crate) fn merge(base: &str, ours: &str, theirs: &str) -> Result<String, Vec<Clash>> {
    let (base, ours, theirs) = (lines(base), lines(ours), lines(theirs));
    let sides = [hunks(&base, &ours), hunks(&base, &theirs)];
    let texts = [&ours, &theirs];
    // Every hunk of both, by where it starts in the base: which side, and which hunk.
    let mut all: Vec<(usize, usize)> = sides
        .iter()
        .enumerate()
        .flat_map(|(side, found)| (0..found.len()).map(move |at| (side, at)))
        .collect();
    all.sort_by_key(|&(side, at)| (sides[side][at].from, side));
    let mut merged = String::new();
    let mut clashes = Vec::new();
    // How far each side's lines are from the base's, past the hunks taken so far.
    let mut shift = [0isize; 2];
    let (mut done, mut next) = (0, 0);
    while next < all.len() {
        // A group: hunks that overlap or touch, from either side.
        let start = sides[all[next].0][all[next].1].from;
        let mut end = sides[all[next].0][all[next].1].to;
        let mut grown = [0isize; 2];
        let mut members = next;
        while members < all.len() && sides[all[members].0][all[members].1].from <= end {
            let hunk = sides[all[members].0][all[members].1];
            end = end.max(hunk.to);
            grown[all[members].0] += (hunk.till - hunk.at) as isize - (hunk.to - hunk.from) as isize;
            members += 1;
        }
        let region = |side: usize| {
            let from = (start as isize + shift[side]) as usize;
            let to = (end as isize + shift[side] + grown[side]) as usize;
            from..to
        };
        let (ours_at, theirs_at) = (region(0), region(1));
        let was = &base[start..end];
        let (one, other) = (&texts[0][ours_at.clone()], &texts[1][theirs_at.clone()]);
        base[done..start].iter().for_each(|line| merged.push_str(line));
        let taken = match (one == other, one == was, other == was) {
            (true, ..) | (_, true, _) => other,
            (_, _, true) => one,
            _ => {
                clashes.push(Clash { ours: ours_at, theirs: theirs_at });
                other
            }
        };
        taken.iter().for_each(|line| merged.push_str(line));
        shift[0] += grown[0];
        shift[1] += grown[1];
        (done, next) = (end, members);
    }
    base[done..].iter().for_each(|line| merged.push_str(line));
    match clashes.is_empty() {
        true => Ok(merged),
        false => Err(clashes),
    }
}

/// `base` with the changes of every side in it, the later side's over the earlier's: a run of
/// lines a side changed shows whole, or not at all where a later side changed one of its lines
/// too. Lines put in at one place are all kept, the earlier side's first, the same lines once.
/// With `each`, lines that were only written over are a run each (rows of a value, which stand
/// by themselves as lines of code do not). Then every side of which a run does not show, with
/// the side over it.
pub(super) fn weave(base: &str, sides: &[&str], each: bool) -> (String, Vec<(usize, usize)>) {
    let was = lines(base);
    let texts: Vec<Vec<&str>> = sides.iter().map(|side| lines(side)).collect();
    // The runs that show: where in the base, whose they are, and their lines.
    let mut shown: Vec<(usize, usize, usize, &[&str])> = Vec::new();
    let mut under = Vec::new();
    for (side, text) in texts.iter().enumerate().rev() {
        for Hunk { from, to, at, till } in hunks(&was, text) {
            let runs = match each && to - from == till - at {
                true => (0..to - from).map(|n| (from + n, from + n + 1, &text[at + n..=at + n])).collect(),
                false => vec![(from, to, &text[at..till])],
            };
            for (from, to, new) in runs {
                // Two runs meet on a line of both, or where one puts lines in amid the other's;
                // two that put lines in at one place, only when the lines are the same.
                let met = shown.iter_mut().find(|(start, end, _, over)| match from == to && start == end {
                    true => from == *start && new == *over,
                    false => from < *end && *start < to,
                });
                match met {
                    // The same change twice is the earlier side's.
                    Some((start, end, over, had)) if (from, to, new) == (*start, *end, *had) => *over = side,
                    Some((_, _, over, _)) => under.push((side, *over)),
                    None => shown.push((from, to, side, new)),
                }
            }
        }
    }
    shown.sort_by_key(|&(from, to, side, _)| (from, to, side));
    under.sort_unstable();
    under.dedup();
    let mut woven = String::new();
    let mut put = |lines: &[&str]| {
        for line in lines {
            if !woven.is_empty() && !woven.ends_with('\n') {
                woven.push('\n');
            }
            woven.push_str(line);
        }
    };
    let mut done = 0;
    for (from, to, _, new) in shown {
        put(&was[done..from]);
        put(new);
        done = to;
    }
    put(&was[done..]);
    (woven, under)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_on_lines_apart_are_both_taken() {
        let base = "a\nb\nc\nd\ne\n";
        assert_eq!(merge(base, "A\nb\nc\nd\ne\n", "a\nb\nc\nd\nE\n").unwrap(), "A\nb\nc\nd\nE\n");
        // Lines added on one side and taken away on the other.
        assert_eq!(merge(base, "a\nb\nb2\nc\nd\ne\n", "a\nb\nc\ne\n").unwrap(), "a\nb\nb2\nc\ne\n");
        // One side alone: the other is the base.
        assert_eq!(merge(base, base, "x\n").unwrap(), "x\n");
        assert_eq!(merge(base, "", base).unwrap(), "");
    }

    #[test]
    fn the_same_change_on_both_sides_is_taken_once() {
        let base = "a\nb\nc\n";
        assert_eq!(merge(base, "a\nB\nc\n", "a\nB\nc\n").unwrap(), "a\nB\nc\n");
    }

    #[test]
    fn the_same_lines_changed_two_ways_clash_and_say_where() {
        let base = "one\ntwo\nthree\nfour\nfive\n";
        let clashes =
            merge(base, "one\ntwo\nTHREE\nfour\nfive\n", "one\ntwo\n3\n3b\nfour\nfive\n").unwrap_err();
        assert_eq!(clashes, [Clash { ours: 2..3, theirs: 2..4 }]);
        // Two changes that touch clash too, and so do two lines put in at one place.
        let touching = merge(base, "one\nTWO\nthree\nfour\nfive\n", "one\ntwo\nTHREE\nfour\nfive\n");
        assert_eq!(touching.unwrap_err(), [Clash { ours: 1..3, theirs: 1..3 }]);
        let put_in = merge(base, "one\nx\ntwo\nthree\nfour\nfive\n", "one\ny\ntwo\nthree\nfour\nfive\n");
        assert_eq!(put_in.unwrap_err(), [Clash { ours: 1..2, theirs: 1..2 }]);
    }

    #[test]
    fn what_neither_side_changed_is_kept_byte_for_byte() {
        let base = "a\r\nb\r\nc\r\nd";
        assert_eq!(merge(base, "a\r\nB\r\nc\r\nd", "a\r\nb\r\nc\r\nd!").unwrap(), "a\r\nB\r\nc\r\nd!");
        assert_eq!(merge("a\nb", "a\nb\n", "a\nb").unwrap(), "a\nb\n", "a last line ended");
    }

    #[test]
    fn a_run_is_found_wherever_empty_lines_put_it() {
        // Read against the base the shown text is one run: `x`, the empty line and `y`.
        let (base, side) = ("a\n\nb\n", "a\n\ny\n\nb\n");
        let shown = "a\nx\n\ny\n\nb\n";
        assert!(holds(shown, base, side) && !holds("a\nx\n\nb\n", base, side));
        assert!(holds("a\nx\n", base, "a\n") && !holds(shown, base, "a\n"));
    }

    #[test]
    fn a_weave_shows_each_run_whole_or_the_later_side_s_over_it() {
        let base = "one\ntwo\nthree\nfour\nfive\n";
        // Runs that share no line are all there, also where they touch.
        let (first, second) = ("ONE\ntwo\nthree\nfour\nfive\n", "one\nTWO\nthree\nfour\nfive!\n");
        assert_eq!(weave(base, &[first, second], false), ("ONE\nTWO\nthree\nfour\nfive!\n".into(), vec![]));
        // Of two that share one, the later side's shows, and the other's not in part.
        let (first, second) = ("one\n2\n3\nfour\nFIVE\n", "one\ntwo\nTHREE\nfour\nfive\n");
        assert_eq!(
            weave(base, &[first, second], false),
            ("one\ntwo\nTHREE\nfour\nFIVE\n".into(), vec![(0, 1)])
        );
        // As rows, each stands by itself.
        assert_eq!(weave(base, &[first, second], true), ("one\n2\nTHREE\nfour\nFIVE\n".into(), vec![(0, 1)]));
        // Lines put in at one place: all of them, the earlier side's first, the same once.
        let (first, second) = ("one\nx\ntwo\nthree\nfour\nfive\n", "one\ny\ntwo\nthree\nfour\nfive\n");
        let both = "one\nx\ny\ntwo\nthree\nfour\nfive\n";
        assert_eq!(weave(base, &[first, second, first], false), (both.into(), vec![]));
        assert_eq!(weave(base, &[], false), (base.into(), vec![]));
        assert_eq!(weave("a\n", &["a\nb", "a\nc"], false).0, "a\nb\nc", "a last line left open");
    }
}
