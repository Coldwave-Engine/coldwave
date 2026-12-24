//! What the game shows and says: the frame, events, physics shapes, the interface, sounds.

use super::*;

/// A rectangle of the world drawn in place of the camera's: frame.capture's, and the one
/// frame.at, frame.in and blame.pixel count the pixels of.
/// What a 3D game draws at a pixel, of `frame.at`.
const DRAWN: Field = field("drawn", Kind::Record, "In a 3D game, what is drawn at the pixel: of every thing with a Mesh, the triangle the ray through the pixel's middle meets first past the near plane, as the thing is drawn (its matrix, its pose's shapes), whatever colliders the game has: {entity, name, part (its place among the model's parts as drawn), mesh and primitive (of its file), triangle (its place among the primitive's), material (its name, or null), masked (its material cuts out under an alpha, which is not looked at), lod (the level of detail drawn at the pixel: 0 the model's own file, 1 or 2 its `.lod1`/`.lod2` beside it; in a band where two are drawn, the one whose screen door keeps this pixel), point, distance}. The device decides a pixel on a triangle's very edge. And how it is lit, as the lit pass works it out (frost_gfx::lit, the pass's twin, held to the device's pixel within one level): light, one {name, kind, share, why} for every light of the game (ambient, sky, sun, point, spot; reflection for the sky mirrored by metal; glow for the surface's own and inherited emission; fog, an independent Fog without Sky, or haze, the Sky's, when it fades the point into its horizon: its share is how far, the lights' theirs of what it leaves), share its part of the pixel's brightness before it is cut to 1 (they sum to 1), why the frame's words (\"in shadow\" from the sun's shadow map read where the pass reads it, \"faces away\", how far, \"outside its cone\"); a point or spot light that gives the pixel nothing because it is off, not among the sixteen the picture chose, or too far away is left out of light and counted in lights_left_out, {off, not_drawn, out_of_reach}; color, the pixel the twin works out [r, g, b]; Material roughness, metal, inherited tint and emission follow the shader. With transparency, color is the premultiplied sRGB surface contribution, cover is its coverage, and light shares describe only that surface; the destination behind it remains unread. unread names the missing calculations and texture samples (white or a flat normal is used for a missing sample), so color and shares are partial while unread is nonempty. Null where no mesh is drawn; a 2D game's answer has none.");

pub(super) const VIEW: Field = optional(
    "view",
    Kind::Record,
    "{left, bottom, right, top}: a rectangle of the world in world units, y upwards as frame.view gives it, drawn in place of what the game's camera shows: what an editor that sees more than the camera, or less, shows. The picture is the rectangle's shape, at the frame's own pixels to a world unit as the camera's zoom gives them, its longer side at most 4096 (then smaller, keeping its shape), before width and height shrink it. What is on the screen (the interface, a Screen thing) is drawn on the camera's rectangle at the camera's scale, never stretched over the view. The game is not changed: the same step, the same checksum. Not with overlay or target. In a 3D game E0449: it is looked at from an eye. Left out: what the camera shows, as ever.",
).compact("2D only: {left, bottom, right, top} in world units, y up; default camera rectangle. Keeps camera pixel density, longest side at most 4096 before shrinking; HUD stays on the camera rectangle. Not with overlay or target; use eye for 3D.");

/// The same `view`, for a command that counts the pixels of its picture.
/// A place a 3D game is looked at from in place of its camera: frame.capture's, frame.at's,
/// frame.in's and frame.view's.
pub(super) const EYE: Field = optional(
    "eye",
    Kind::Record,
    "In a 3D game, {at: [x, y, z], turn: [x, y, z, w], fov?, near?, far?, ortho?}: a place the game is looked at from in place of its Camera, for this answer only: what an editor that looks around a paused game draws, picks and measures through. at is in the world; turn is a quaternion as a Transform's qx to qw, one long (made so within a hundredth, refused beyond), looking along its own -z with +y up; fov (degrees bottom to top, 1 to 179), near (0.0001 or more) and far (more than near, or 0 for none) are the game Camera's where left out. ortho, in place of fov, is a picture with no perspective (a Top, Front or Side view): how many world units it shows from its bottom to its top, more than 0; its far end, where far is 0 or the Camera's is, is 10000 past near, its view_projection has w 1 everywhere, and a hit's distance is then measured along the way the eye looks, from the plane it is in. The picture is width by height pixels, the command's own (1 to 4096 each, the frame's where left out), drawn at exactly that size, and fov and ortho are held from bottom to top whatever its shape, so a wider picture shows more to the sides. The answer's view_projection is this eye's and that shape's, and frame.at and frame.in ask the picture it shows. What the layers draw (a HUD) is the game's own view and is left out: not drawn, and no hit. Nothing is written or kept: the world, its checksum, the input and the next answer without an eye are as they were. E0449 in a 2D game, whose view is a rectangle.",
).compact("3D only: {at: [x,y,z], turn: [x,y,z,w], fov?, near?, far?, ortho?}; world position and unit quaternion looking along -z, +y up. Defaults from Camera; fov 1..179 degrees vertically, near >= 0.0001, far > near or 0 for none, ortho > 0 replaces fov. Size is width/height (1..4096), default frame size; HUD excluded. Does not change the game.");

/// Whose eyes the picture is seen through, for every command of the frame.
pub(super) const PLAYER: Field = optional(
    "player",
    Kind::Integer,
    "The player whose picture it is, counting from 0: their camera, their HUD and the things For them (frost reference For), for this answer alone. E0415 for one the game has not. Left out: the player the program shows, 0 in a game played alone.",
);

/// The size of an eye's picture, for a command that asks about its pixels.
pub(super) const POSE: Field = optional(
    "pose",
    Kind::Record,
    "In a 3D game, {entity, clip, time?}: one thing (by name or id, with a Mesh whose model has clips) drawn time seconds (0 or more; left out 0) into one of its model's clips, for this answer alone, in place of what its Pose says: what an editor scrubbing a clip on a thing in the game shows. Nothing is written: the world, its checksum, its Pose and what the recording replays are as they were, and the next answer without it draws the Pose again. A clip that goes round is drawn round, one that does not holds its end, as a Pose plays it. Picking (frame.at, frame.in) meets things by their box at rest, with or without it. Refused (BadParams) for a thing with no Mesh, a model with no clips, or a clip its model has not, naming its clips.",
).compact("3D only: {entity, clip, time?}; preview a Mesh model clip at time in seconds (>= 0, default 0), overriding Pose for this answer only. Requires a model with that clip; picking uses bounds at rest.");

pub(super) const EYE_WIDTH: Field = optional(
    "width",
    Kind::Integer,
    "With eye: the width in pixels of the picture it is asked about, 1 to 4096, as a frame.capture with the same eye, width and height draws it: the pixels counted, the boxes and view_projection are that picture's. Left out: the frame's. Without eye it is refused: the game's own picture is the frame's size.",
);
pub(super) const EYE_HEIGHT: Field = optional(
    "height",
    Kind::Integer,
    "With eye: the picture's height in pixels, 1 to 4096. Left out: the frame's.",
);

pub(super) const VIEW_PIXELS: Field = optional(
    "view",
    Kind::Record,
    "{left, bottom, right, top}, as frame.capture takes it: x and y are then pixels of that picture at its full size (before width and height shrink it), and boxes are counted in them too. Left out: pixels of the frame.",
);

const FILL: Field = optional(
    "fill",
    Kind::Scalar,
    "true: the game's own camera draws the frame into a picture of exactly width by height pixels (both needed, 1 to 4096) with no bars: the frame in the middle, as large as fits at its own shape, its interface laid out in it as ever, and beside it what the same camera sees on (in 3D, its meshes, the camera's field of view held within the frame), so the frame's part is the game's own picture. game_rect says where it is. Not with eye, view, target or overlay. Left out: false.",
);
const GAME_RECT: Field = field(
    "game_rect",
    Kind::Record,
    "With fill: {x, y, w, h}, where the frame stands in the picture, in whole pixels from its top left; the rest is what the camera sees beside it. Left out without fill.",
);

pub(super) const FRAME_CAPTURE: Command = Command {
    name: "frame.capture",
    summary: "Use to see the current game or a recorded step as an image, optionally with physics overlays. Needs a graphics adapter.",
    about: "Draws the game as it is now, off-screen, and returns the picture: whole, or shrunk to fit inside a width and a height for a client that shows it small.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("width", Kind::Integer, "The most pixels across, 1 or more. The picture keeps its shape, the smaller of the two bounds decides, and it is never larger than the frame. A project with filter = \"linear\" is shrunk smoothly, any other to hard pixels. Left out: no bound. With eye: the picture's width, exactly, 1 to 4096, drawn at that size and never shrunk; left out, the frame's."),
        optional("height", Kind::Integer, "The most pixels down, 1 or more. Left out: no bound. With eye: the picture's height, exactly, 1 to 4096; left out, the frame's."),
        optional("overlay", Kind::Text, "\"physics\": every collider's outline, every joint and every contact drawn over the frame, one pixel wide, from what physics.read answers. Grey is static, blue kinematic, green dynamic, yellow a mover, pink a sensor, orange a one-way platform, white a joint and red a contact. In a 3D game each collider is the lines that show its shape where its body is now (a box's edges, a sphere's three rings, a capsule's and a cylinder's rings and sides, a ground's rows and columns, the triangles of a mesh's or a hull's model), drawn through the picture's own view_projection over everything, nothing hidden by what stands in front; its joints and contacts are not drawn. \"skeleton\": the bones of every thing a 3D game poses (a Pose on a model with bones), as the pose drawn places them, a pose asked for the picture's too: a yellow (ffec27) line from each bone to the bone above it and a white 3-pixel square at each joint, over everything, one pixel wide; refused in a game with no rigged model. Left out: the frame alone.").compact("physics: collider, joint and contact outlines; skeleton: bones over posed 3D models, refused without a rigged model. Default: no overlay."),
        optional("target", Kind::Text, "One of the frame graph's own targets, by its name in the project's [render], as the frame left it, in place of the frame: what a pass drew before an effect read it. A 16-bit float target is cut to 0 to 1. Not with overlay, and not with eye, whose picture keeps none. Left out: the frame. render.passes lists the targets."),
        VIEW,
        EYE,
        POSE,
        PLAYER,
        optional("step", Kind::Integer, "A step to draw in place of the game as it stands: the picture a `game.seek` to that step would show, without seeking. The run is the one a seek winds through, the game loaded from its files and stepped on its recording (at rest past its end), not input held live; the engine plays it aside from the moment it keeps nearest at or before the step (else from the start, on a game loaded aside from the same files) and draws that world, with eye, pose, view and the rest as for any picture. The game is not moved: its step, world, checksum and kept moments and snapshots are as they were. Refused past the furthest of the steps the session has played, its recording's end and its replay's. Its cost is the replay: about a step's time a step from the moment it starts at.").compact("Render a recorded step without moving the game; uses recorded input, not held live input. At most the latest of the played step, recording end and replay end; costs replay from the nearest kept moment."),
        optional("from", Kind::Integer, "A snapshot's id (game.snapshot): draw the game a game.try of `inputs` from it would leave, without moving the game, byte for byte what that try then a capture shows. Played aside: the game's step, world, checksum, kept moments and snapshots are as they were, and eye, pose, view and overlay combine as for any picture. Refused when the game has had a change since the snapshot that playing the inputs does not make again: a client's change at a step inside the stretch (named, with its step and command), or a script's code swapped since. Not with `step`. Its cost is the replay: a step's time a step, and a copy of the world each way.").compact("Snapshot id: render the result of a trial using inputs and steps without moving the game. Not with step; refuses intervening client edits or reloaded code that the trial cannot replay."),
        optional("inputs", Kind::Records, "With `from`: the input to play from the snapshot, as game.try takes it, one {steps, ACTION: value, ..., player} per stretch. Left out: none, every player at rest."),
        optional("steps", Kind::Integer, "With `from`: how many steps to play, each player at rest past their own inputs. Left out: as many as the longest player's inputs come to."),
        FILL,
        optional("fast", Kind::Scalar, "true: the PNG is written 25 to 35 times faster and is a tenth to a fifth larger, with the same pixels; for a picture shown live and thrown away. Left out: as small as it can be."),
        optional("times", Kind::Scalar, "true: the answer says what the picture took, as took. Left out: false."),
        optional("behind", Kind::Scalar, "true: for a client that plays the game, a step and a capture in turn. The frame is drawn and handed to the card, its read-back, PNG and text are left to another thread, and the answer is the picture of the capture before this one, which that thread made while the game stepped: the capture waits for neither the card nor the PNG (12 of 22 ms a picture on a city of 87,000 things). step says which step the picture shows, behind how many steps that is before the game's and late whether it is a capture before's; width, height, view and view_projection are that picture's. The first answers its own picture, waited for (late false), and so does one after the game was wound back or the frame's size, width, height or fast changed; the one after answers that picture again. A capture of the frame without behind answers the game as it stands and lets the waiting one go: send one when play stops. Its pixels are the frame's, the same in every run; only when a picture is ready moves with the machine. Not with eye, view, target, overlay, pose, step, from or player. Left out: false.").compact("true: answer the previous behind-capture's picture, made on another thread while the game stepped (no wait for GPU or PNG); step, behind and late say which it is. Send a plain capture when play stops. Not with eye, view, target, overlay, pose, step, from, player."),
        optional("unless", Kind::Text, "The id an earlier answer gave the picture the client holds, or \"\" when it holds none. The answer then has id, the name of this picture (its size and every pixel, the same in every run), and same: when it is the picture named, png is null and no PNG is written or sent. Left out: no id, and the PNG always."),
    ],
    result: &[
        field("png", Kind::Png, "The frame as a PNG file, in base64. null when unless named this picture."),
        field("width", Kind::Integer, "The picture's width in pixels."),
        field("height", Kind::Integer, "The picture's height in pixels."),
        field("view", Kind::Record, "The part of the world the picture shows, {left, bottom, right, top} in world units, as frame.view gives it: the world at the picture's edges, whatever size it is shrunk to. With view, the view asked: the rectangle the picture shows, to its edges. null with eye: its picture shows no rectangle of a flat world, and view_projection says what it shows."),
        field("view_size", Kind::Record, "{width, height}: with view, the picture's size in pixels as it was drawn, before width and height shrink it: the frame's own pixels to a world unit at the camera's zoom, unless the longer side would pass 4096 (then fewer, the same each way). Pixels of frame.at, frame.in and blame.pixel with the same view are of this size. null without view."),
        field("view_projection", Kind::Numbers, "In a 3D game, the 16 numbers the meshes of this picture were drawn with: the matrix from the world to clip space, its four columns one after another (column-major), multiplied with a point (x, y, z, 1) on the right. After the divide by w, clip x and y from -1 to 1 span the whole picture, bars included, x to the right and y up, so a point is at the pixel ((x + 1) / 2 * width, (1 - y) / 2 * height); depth is reversed, 1 at the camera's near plane and 0 at its far one (or towards 0 for ever with no far plane), and a point behind the camera has w at or below 0. It is the camera of the step drawn, paused or sought to as it is; a pass that bends the picture (panini) moves its pixels from where this puts them. Left out in a 2D game, whose view says it."),
        GAME_RECT,
        field("step", Kind::Integer, "With behind: the step the picture shows. Left out without behind."),
        field("behind", Kind::Integer, "With behind: how many steps the picture is behind the game, 0 when it is the game as it stands. Left out without behind."),
        field("late", Kind::Scalar, "With behind: true when the picture is that of a capture before this one, false when it is this capture's own, waited for. Left out without behind."),
        field("id", Kind::Text, "With unless: this picture's name, 16 hex digits, to send as unless next time. Left out without unless."),
        field("same", Kind::Scalar, "With unless: whether the picture is the one named; png is then null. Left out without unless."),
        field("took", Kind::Record, "With times true: {draw, read, encode, text}, what the picture took in milliseconds: its drawing, submitted (the device's wait is in read); its read back from the device, with the physics drawn over it and its shrinking; its PNG; and its base64 text. With behind, draw is this frame's, read what this capture waited for the picture it answers, encode and text 0, and aside {read, encode, text} what that picture took on the other thread. Time is not part of the game and differs from run to run. Left out without times."),
    ],
    run: run::frame_capture,
};

#[cfg(feature = "show")]
pub(super) const FRAME_SHOW: Command = Command {
    name: "frame.show",
    summary: "Use to show the playing game in an editor on this machine at full rate: the frame handed over on the graphics card, no PNG. macOS only.",
    about: "Draws the game as it stands and copies the frame, on the graphics card, into the next of three pictures shared with programs of this user on this machine (IOSurfaces, made at the first call and again when the frame's size changes), and answers which to show: nothing is read back, encoded or sent but the answer. The card is not waited for: the picture answered is the one the call before copied into (step and behind say which step it shows), except the first after the pictures were made, which is this call's own, waited for. The client finds each picture by its id (IOSurfaceLookup, once) and shows surfaces[shown] as it is: 8-bit RGBA, rows from the top, the frame's own pixels. With width, height and fill, as frame.capture draws at that size. E0209 elsewhere than macOS or on a device that is not Metal's. A picture to keep, test or send is frame.capture's. docs/editor-frames.md.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("width", Kind::Integer, "With fill: the picture's width, exactly, 1 to 4096."),
        optional("height", Kind::Integer, "With fill: the picture's height, exactly, 1 to 4096."),
        FILL,
        PLAYER,
    ],
    result: &[
        field("surfaces", Kind::Numbers, "The ids of the three shared pictures (IOSurfaceID), the same until the size changes."),
        field("shown", Kind::Integer, "The index in surfaces of the picture to show now."),
        field("width", Kind::Integer, "The pictures' width in pixels."),
        field("height", Kind::Integer, "The pictures' height in pixels."),
        field("step", Kind::Integer, "The step the shown picture is of."),
        field("behind", Kind::Integer, "How many steps the shown picture is behind the game, 0 when it is the game as it stands."),
        field("view", Kind::Record, "The part of the world the shown picture shows, as frame.capture says it."),
        field("view_projection", Kind::Numbers, "In a 3D game, the matrix the shown picture's meshes were drawn with, as frame.capture says it. Left out in a 2D game."),
        GAME_RECT,
        field("took", Kind::Record, "{draw, copy}: milliseconds to draw this frame and to hand its copy to the card (with the wait for the shown picture, nearly nothing but the first time). Not part of the game."),
    ],
    run: run::frame_show,
};

pub(super) const FRAME_AT: Command = Command {
    name: "frame.at",
    summary: "Use to pick objects at a pixel or diagnose a dark pixel through its materials and light contributions. Needs no graphics adapter.",
    about: "Says what is drawn at a pixel of the frame: every entity that draws there, the one in front first. It asks the batch a frame is drawn from, so it needs no graphics device, takes no picture and changes nothing. In a 3D game it also says each thing the ray through the pixel meets, by its collider or else its mesh's box, the nearest first. What an editor asks to pick the thing under the pointer.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("x", Kind::Integer, "The pixel's column, 0 at the frame's left edge, as in a frame.capture at full size."),
        field("y", Kind::Integer, "The pixel's row, 0 at the frame's top edge."),
        VIEW_PIXELS,
        EYE,
        POSE,
        PLAYER,
        EYE_WIDTH,
        EYE_HEIGHT,
    ],
    result: &[STEP, field("x", Kind::Integer, "The column asked."), field("y", Kind::Integer, "The row asked."), HITS, DRAWN],
    run: run::frame_at,
};

pub(super) const FRAME_IN: Command = Command {
    name: "frame.in",
    summary: "Use to select objects whose drawn bounds touch a box in the frame. Tests bounds, including transparent regions.",
    about: "Says what is drawn inside a box of the frame: every entity that draws something whose box touches it, the one in front first. By boxes only: a sprite is there though its picture is clear where the box is. In a 3D game it also says each thing whose box, as the camera projects it, touches the box asked. What an editor asks to select with a rubber band.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("x", Kind::Integer, "The box's left column, a pixel of the frame as frame.at counts them."),
        field("y", Kind::Integer, "The box's top row."),
        field("w", Kind::Integer, "Its width in pixels, 1 or more. A box that runs past the frame is cut at its edge."),
        field("h", Kind::Integer, "Its height in pixels, 1 or more."),
        optional("ids", Kind::Scalar, "true: ids lists each entity's id once, in the order of its first hit, and hits is empty: a client that wants only which things are there gets a small answer (Night City's whole frame: 9.3 MB of hits). Left out: false, and no ids."),
        optional("limit", Kind::Integer, "At most this many hits, the first ones (with ids, at most this many ids); more then says how many were left out. Left out: at most 10,000, and more only when that cut some (a whole frame of a world of things has as many hits as things: 100,000 of them are 25.7 MB)."),
        optional("entities", Kind::Texts, "Only these things, each by name or id as world.get takes one: what each draws whose box touches the box asked (the whole frame's box, for where a picked thing is drawn), the one in front first. It looks at their own quads alone, so it costs the same in a world of any size. A name or id no living thing has draws nothing. Left out: every thing."),
        optional("hairs", Kind::Scalar, "true: hits are the hairs of Fur drawn in the box instead, each {entity, component, line, wide, covers}: line the points of the world it goes through from root to tip, wide its breadth at each (metres), bent, blown and wet as drawn; covers how much of what is behind it a pixel of it covers, 0 to 1. Worked out on the CPU. Hairs a nearer thing hides are among them, and a material's `vertex` moves none. Left out: false."),
        VIEW_PIXELS,
        EYE,
        POSE,
        PLAYER,
        EYE_WIDTH,
        EYE_HEIGHT,
    ],
    result: &[
        STEP,
        field("x", Kind::Integer, "The box's left column."),
        field("y", Kind::Integer, "Its top row."),
        field("w", Kind::Integer, "Its width, cut at the frame's edge."),
        field("h", Kind::Integer, "Its height, cut at the frame's edge."),
        field("more", Kind::Integer, "How many hits (or ids) were left out: with limit always, and without one only when more than 10,000 were cut to 10,000."),
        field("ids", Kind::Texts, "With ids: each entity's id once, the one in front first. Only with ids."),
        field("hits", Kind::Records, "One record per entity and component, as frame.at gives them, with coverage and tile null: no one pixel is meant, and alpha is the most the entity's own colour and Opacity give, without its picture. In a 3D game, also every thing whose projected box, as frame.at gives it, touches the box asked, the nearest part first, with projected true and no point or distance."),
    ],
    run: run::frame_in,
};

pub(super) const FRAME_VIEW: Command = Command {
    name: "frame.view",
    summary: "Use to convert between frame pixels and world coordinates using the current or requested camera view.",
    about: "Says how big the frame is and which part of the world it shows, as the game's camera looks now. It draws nothing, needs no graphics device and changes nothing. With eye, in a 3D game, as it is looked at from there. What an editor asks to put a point of the world on the picture, or a pixel of the picture in the world.",
    trust: Trust::Read,
    read_only: true,
    params: &[EYE, PLAYER, EYE_WIDTH, EYE_HEIGHT, FILL],
    result: &[
        STEP,
        field("width", Kind::Integer, "The frame's width in pixels, as frame.at counts them and frame.capture draws them at full size; with fill, the picture's."),
        field("height", Kind::Integer, "The frame's height in pixels."),
        field("passes", Kind::Texts, "The frame graph's passes that run, in order, by name: one, \"layers\", for a project with no [render]. render.passes says what each does."),
        field("view", Kind::Record, "{left, bottom, right, top}: the world's x at the frame's left and right edges and its y at its bottom and top edges, in world units, y growing upwards. A point of the world at x, y is at the pixel ((x - left) / (right - left) * width, (top - y) / (top - bottom) * height). With no Camera the world and the frame are the same; with one, the Camera's Transform is at the frame's middle and its zoom, when above 0, shows that many times less. What is on the Screen is placed in the frame's own pixels: the camera does not move it."),
        field("view_projection", Kind::Numbers, "In a 3D game, the 16 numbers a frame.capture of the frame at its own shape draws its meshes with now: the matrix from the world to clip space, its four columns one after another (column-major), multiplied with a point (x, y, z, 1) on the right. After the divide by w, clip x and y from -1 to 1 span the whole picture, bars included, x to the right and y up, so a point is at the pixel ((x + 1) / 2 * width, (1 - y) / 2 * height); depth is reversed, 1 at the camera's near plane and 0 at its far one (or towards 0 for ever with no far plane), and a point behind the camera has w at or below 0. It is the camera of the step drawn, paused or sought to as it is; a pass that bends the picture (panini) moves its pixels from where this puts them. Left out in a 2D game, whose view says it. With fill, the filled picture's."),
        GAME_RECT,
    ],
    run: run::frame_view,
};

pub(super) const RENDER_PASSES: Command = Command {
    name: "render.passes",
    summary: "Use to inspect the frame graph, dropped passes and last draw costs when debugging rendering or performance.",
    about: "Says how the frame is drawn: the frame graph as it runs, compiled from the project's [render] (or the one pass of a project without it), the passes it dropped, the targets and which share a texture, and the pipelines built for it before the first frame, with the draws each pass made and the milliseconds it took on the CPU in the last picture drawn. It draws nothing and needs no graphics device.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        STEP,
        field("declared", Kind::Scalar, "true when the project has a [render] table; false for the implicit graph."),
        field("passes", Kind::Records, "One per pass that runs, in order: {name, into, read, clears, bars, pipeline} and, for a pass that draws, draws = \"layers\" with from and to (null for no bound), \"meshes\" or \"sky\", or for an effect, effect with threshold and strength. A sky the next pass of meshes draws behind them has within, that pass's name: its time and draw are counted there. into is the target written (\"frame\" for the frame), read the targets read, clears whether it is the first pass into its target, bars whether it draws the bars beside a frame of another shape last, pipeline a place in pipelines. draw_calls is how many draws the pass made in the last picture drawn (a frame.capture, or a frame in a window): one a run of quads with one picture, one a run of one mesh in one material, one the sky (none with no Sky), one an effect; null before any picture is drawn. cpu_ms is the milliseconds the pass took on the CPU in that picture: the engine recording its commands and handing them to the device, measured by the clock, so another run says another number (a measurement, never part of a checksum or a picture); null before any picture is drawn. gpu_ms is the milliseconds the pass took on the graphics card, from its timestamps at the pass's beginning and end in the latest frame whose times came back (they come a few frames late, and are never waited for): null on a device without timestamps (WebGL2, the iOS simulator) and before they come; a measurement too."),
        field("culled", Kind::Texts, "The passes dropped because nothing they write reaches the frame."),
        field("targets", Kind::Records, "One {name, format, size, texture, shares} per target declared: format \"rgba8\" or \"rgba16f\"; size \"frame\", \"frame/N\" or pixels; texture the texture it is drawn into, null when every pass using it was dropped; shares the other targets in the same texture, never alive at once with it."),
        field("textures", Kind::Integer, "How many textures the targets take."),
        field("pipelines", Kind::Records, "One {draws: \"quads\", \"shapes\", \"meshes\", \"sprites\" (a material's, with material) or \"sky\"} or {effect} per pipeline, with the format it writes: all made when the graph was made ready, none while playing."),
    ],
    run: run::render_passes,
};

pub(super) const RENDER_REFLECTIONS: Command = Command {
    name: "render.reflections",
    summary: "Use to trace a 3D game's reflection probes again now, after its scene changed, where its light is kept live.",
    about: "Traces every reflection probe of the game's baked light ([render.baked] reflections) again whole, in the next frame drawn (a frame.capture, or a frame in a window), from the scene as it stands then: the moving things where they are, its lights as they are. Live light ([render.baked] live) traces a few rows of one probe a step on its own, so a probe it has not come back to yet shows the scene as it was; this brings them all up to date at once. Rendering only: the world, its step and its checksum are untouched, and a game that stands still draws the next frame with them. A game whose light is not kept live has none of what tracing needs, and nothing changes.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        STEP,
        field("live", Kind::Scalar, "true when the game keeps its light live, so the probes are traced again; false when it does not, and nothing changes."),
        field("probes", Kind::Integer, "How many reflection probes are traced again: 0 when live is false or the game has none."),
    ],
    run: run::render_reflections,
};

pub(super) const EVENTS_READ: Command = Command {
    name: "events.read",
    summary: "Use to inspect events sent in the most recent step before stepping again.",
    about: "Reads the events the last step sent. They stay readable until the next step starts.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("name", Kind::Text, "Only events with this name. Left out: every event.")],
    result: &[
        STEP,
        field(
            "events",
            Kind::Records,
            "One {name, entity, other, value} per event, in the order sent. entity, other and value may be null; other is the second entity of a contact or a sensor event.",
        ),
    ],
    run: run::events_read,
};

pub(super) const GROUND_AT: Command = Command {
    name: "ground.at",
    summary: "Use to find the terrain height and normal beneath a world point in a 3D game.",
    about: "Reads the ground under a point: of the things with a Ground (a height field, `.ground.toml`) the lowest whose field is under x and z, the height of its surface there and its normal, as the cooked heights have it: each cell two triangles, split from its corner nearest -x and -z, the way the physics splits it. A Ground is placed by its thing's Transform (x, y, z; its turn and scale are not read). Nothing is changed.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("x", Kind::Number, "Metres along x, in the world."),
        field("z", Kind::Number, "Metres along z, in the world."),
    ],
    result: &[
        STEP,
        field("entity", Kind::Text, "The thing whose ground is there, by its name (or id); null where no ground is."),
        field("height", Kind::Number, "The surface's y there, in the world; null where no ground is."),
        field("normal", Kind::Numbers, "The surface's normal there, [x, y, z], one long and up; null where no ground is."),
        field("layers", Kind::Numbers, "Each of the ground's picture layers' weight there, in their order, adding up to 1 (the rule its pictures are drawn by); empty for a ground with no layers, drawn in its colour."),
    ],
    run: run::ground_at,
};

pub(super) const PHYSICS_READ: Command = Command {
    name: "physics.read",
    summary: "Use to inspect collider shapes, contacts, joints and wheels when diagnosing collisions or drawing physics overlays.",
    about: "Reads every collider's shape, every point where bodies touch, every joint and every vehicle's wheels, as the last step left them, in world units, each shape as large as its thing's scale makes it: what an editor draws over the game.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        STEP,
        field(
            "paused",
            Kind::Scalar,
            "true while a script holds the simulation with physics.pause(true): nothing moves, and the answer stays as the last step that ran left it.",
        ),
        field(
            "shapes",
            Kind::Records,
            "One {entity, body, points, radius, closed, sensor, one_way} per shape, in entity order. body is \"static\", \"kinematic\", \"dynamic\" or \"mover\". points are [x, y] pairs: one with a radius is a circle, two with a radius a capsule, more an outline that joins up when closed is true. In a 3D game (`space = \"3d\"`) one {entity, body, shape, size, at, turn, sensor} instead: shape is \"box\", \"sphere\", \"capsule\", \"cylinder\", \"ground\", \"mesh\" or \"hull\", size its width, height and depth (a ground's, a mesh's and a hull's those of the box round it), at its middle [x, y, z] and turn a quaternion [x, y, z, w]; contacts are empty there, and each joint is {entity, kind, a, b, axis}: where it holds what it is joined to and its own entity, [x, y, z] each, and a hinge's axle or a slider's line one long ([0, 0, 0] for the rest).",
        ),
        field(
            "contacts",
            Kind::Records,
            "One {a, b, at, normal} per point where a moving body touches something: the two entities, the point, and the unit direction from a to b.",
        ),
        field(
            "joints",
            Kind::Records,
            "One {entity, kind, a, b} per joint, in entity order: the entity that has the Joint, its kind, the point it holds on what it is joined to and the point it holds on its own entity. The two are the same point for every kind but \"distance\", unless the joint is being pulled apart.",
        ),
        field(
            "vehicles",
            Kind::Records,
            "One {entity, wheels} per `Vehicle` of a 3D game, in entity order: the entity that has it, and its four wheels, front left, front right, back left, back right, each {x, y, z, qx, qy, qz, qw, touching}: its middle, its turn as a quaternion (the car's, then its steering, then its rolling: that of a wheel shaped in the car's own frame, its axle along x) and whether it is on something. Empty in a 2D game.",
        ),
    ],
    run: run::physics_read,
};

pub(super) const UI_TREE: Command = Command {
name: "ui.tree",
    summary: "Use to inspect menu layout, widget values and focus without a screenshot, or find a control to press.",
about: "Reads the game's interface as it is laid out now: every node's box, what it is, its value and which has the focus. What a client reads to see a menu without a picture, and to know where to press.",
trust: Trust::Read,
read_only: true,
params: &[],
result: &[
    STEP,
    field(
        "focus",
        Kind::Text,
        "The entity that has the focus, by its name when it has one and its id otherwise. null: none has.",
    ),
    field(
        "modal",
        Kind::Text,
        "The shown modal node that has the interface, named the same way: only the nodes in it can be used. null: none is shown.",
    ),
    field(
        "nodes",
        Kind::Records,
        "One {entity, name, parent, x, y, w, h, turn, shown, kind, value, off, locked, text} per entity with a Node, in entity order. parent is the id of the node it is in, or null. x and y are the middle of its box and w and h its size, in frame units for a node with Screen. turn is how far the box is turned about that middle, in degrees anticlockwise: its own Node.turn and that of every node it is in. shown is false for a hidden node and everything in one. kind is \"box\", \"button\", \"slider\", \"choice\", \"toggle\" or \"bar\"; value is a slider's or a bar's value, a choice's index, whether a toggle is on, and null for the rest. off is true for a button that is off, locked for a node that takes the focus and refuses to be used. text is what the node reads: its own Text, or that of the entity its label names; null when it has neither. A game with no interface has no nodes.",
    ),
],
run: run::ui_tree,
};

pub(super) const UI_FOCUS: Command = Command {
name: "ui.focus",
    summary: "Use to focus an available interface control immediately without stepping the game.",
about: "Gives a node the interface's focus, as a script's ui.focus does: at once, with no step. A node that cannot have it now (it is hidden, off, not something a person uses, or shut out by a modal node) is not given it, and the answer says where the focus is.",
trust: Trust::Write,
read_only: false,
params: &[field("entity", Kind::Text, ENTITY)],
result: &[
    STEP,
    field(
        "focus",
        Kind::Text,
        "The entity that has the focus now, by its name when it has one and its id otherwise. null: none has.",
    ),
],
run: run::ui_focus,
};

pub(super) const AUDIO_REQUESTS: Command = Command {
    name: "audio.requests",
    summary: "Use to check which sounds a run requested even without a sound device. Sound requests are output, not gameplay state.",
    about: "Lists what the game asked to be heard, and felt in the hand. Sound and haptics are output only: requests are written down whether or not anything plays them, and are never part of the world or its checksum.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("since", Kind::Integer, "Only requests made in this step or a later one. Left out: all that are kept. To follow a game, ask again with the step of the last answer plus one.")],
    result: &[
        STEP,
        field("made", Kind::Integer, "How many requests the game has made since it was loaded. Only the latest 256 are kept, which a busy game makes in a few seconds: read every few steps to miss none."),
        field("sounds", Kind::Texts, "The sounds the game loaded: the names a request can use."),
        field(
            "requests",
            Kind::Records,
            "The latest 256, oldest first: {step, request, name, volume, pitch, pan, seconds}. request is \"play\", \"music\", \"stop\" (after fading out over seconds), \"volume\" (of everything), \"effects\" (the volume of sounds played once), \"mono\" (everything summed to one channel, with on: true, or as mixed, false), \"haptic\" (a buzz in the player's hand; name is its kind: light, medium, heavy, success, warning or error), \"pause\", \"resume\" or \"fade\" (the music's own volume moving to a level over seconds); step is the step it was made in, 0 for one made while loading; pan is where a played sound is heard from, -1 left to 1 right; name, volume, pitch, pan and seconds are null where the request has none. game.reset starts the list again, and game.restore puts it back as it was at the snapshot.",
        ),
        field("music", Kind::Record, "The music playing now, as the requests say: {name, since, paused}, since the step it was asked for in (0 while loading) however long ago, paused while a pause is not resumed. null before music is asked for, and once it is stopped. Put back with the game by game.restore, and by a seek as the steps played again ask."),
    ],
    run: run::audio_requests,
};
