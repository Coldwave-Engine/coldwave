//! A film of the recorded run from cameras that are not in the game (`frost film`,
//! `crate::film`), declared here and listed in [`super::CATALOGUE`]: a camera file held to
//! the run, and a camera's picture at any step. Both play the run aside and change nothing;
//! the film itself is written by `frost film`, which an agent runs.

use super::{field, optional, Command, Kind, Trust};
use crate::film;

const CAMERAS: &str = "The camera file: its name beside the project file (\"shots.toml\"), or its TOML text itself, so a camera can be tried without writing a file. docs/film.md says its keys: [camera.NAME] with keys (each {step, at, look, fov, ease, ...}), follow, orbit, at or game = true; [[cut]] with camera and steps = [FIRST, LAST] (rate) or hold = STEP with seconds; [overlay]; [sound].";

pub(super) const FILM_CHECK: Command = Command {
    name: "film.check",
    summary: "Use to check a camera file against the recorded run before filming: each camera's steps, each film's length, or the error at its line.",
    about: "Reads a camera file and plays the game's recorded run aside, with no picture, holding the file to the run: every key a camera file takes, a thing a camera names living across the steps it films, a cut inside the run. Answers the cameras' spans and the films frost film would write (a take of each camera when the file has no cuts, film when it has), or the first error with its file, line, column, code (E0596 at a place in the file, E0591 the file and the run do not fit) and words, as frost film prints it. The served game is not touched.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("cameras", Kind::Text, CAMERAS),
        optional("fps", Kind::Number, "Frames a second the films are counted at, 1 to 240. Left out: 60."),
    ],
    result: &[
        field("ok", Kind::Scalar, "Whether the file holds to the run."),
        field("errors", Kind::Records, "{file, line, column, code, said} of the first error, none when ok; file, line and column are null for an error of the run as a whole."),
        field("end", Kind::Integer, "The run's last step: the recording's, or what the file names for a game with none. null with an error."),
        field("cameras", Kind::Records, "{name, from, to}: each camera and the steps it films."),
        field("films", Kind::Records, "{name, frames, seconds, segments}: each film frost film writes, NAME.mp4."),
        field("seconds", Kind::Number, "The longest film's length in seconds."),
    ],
    run: film::film_check,
};

pub(super) const FILM_STILL: Command = Command {
    name: "film.still",
    summary: "Use to see a camera's picture at steps of the recorded run, side by side, to judge its framing before filming.",
    about: "Draws a camera of a camera file at steps of the game's recorded run, played aside from a keyframe (the served game is not touched), one moment each with no motion blur, the pictures side by side in one PNG: how a film frame at that step is framed. Refused in words for a camera the file does not have, and with the camera file's own errors (E0596, E0591) as film.check says them.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("cameras", Kind::Text, CAMERAS),
        field("camera", Kind::Text, "The camera's name, as [camera.NAME] gives it."),
        optional("steps", Kind::Integers, "The steps of the run, 1 to 16, each a picture left to right. Left out: the first step the camera films."),
        optional("width", Kind::Integer, "Each picture's width in pixels, 2 to 8192. Left out: 640."),
        optional("height", Kind::Integer, "Each picture's height in pixels, 2 to 8192. Left out: 360."),
    ],
    result: &[
        field("png", Kind::Png, "The pictures side by side as a PNG file."),
        field("width", Kind::Integer, "Its width: each picture's times how many."),
        field("height", Kind::Integer, "Its height."),
        field("steps", Kind::Integers, "The steps drawn, in order."),
    ],
    run: film::film_still,
};
