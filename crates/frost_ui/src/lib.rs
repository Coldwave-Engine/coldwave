//! Coldwave layer 3: a game's interface. Menus, buttons, sliders and the boxes they sit
//! in are entities like any other, written in the scene file; this crate lays them out
//! and drives them from input actions, once per fixed step, before the scripts.
//!
//! Like every subsystem it knows no other: it reads and writes components by name, so a
//! node's place goes into its `Transform` and its size into its `Rect` without this
//! crate seeing the renderer. Everything it keeps between steps is in the world (the
//! components here, and one kept state for the focus), so the checksum covers it, a
//! snapshot restores it and a recording plays it back.
#![doc = include_str!("../reference.md")]

mod error;
mod focus;
mod layout;
#[cfg(feature = "screens")]
pub mod screens;
mod scroll;
mod seen;
mod widgets;

use frost_core::{
    ActionId, ComponentId, Entity, InputFrame, PlayerId, Range, Schema, Value, World, WorldError,
};

pub use error::UiError;
pub use focus::{kept_things, FocusRead};
use layout::{Placed, Scratch};

/// The interface as a game's author reads it, in Markdown: the components, the project
/// file's `[ui]` table, focus and events. This crate's documentation includes it and
/// `frost reference` prints it; a test checks its table against what [`Ui::new`] declares.
pub const REFERENCE: &str = include_str!("../reference.md");

/// How big an entity's `Text` is drawn, in the units of its `Transform`: its width and
/// its height. The interface knows no renderer, so whoever steps it says; `None` when
/// nothing draws text, and such a node keeps the size it was given.
pub type Measure<'a> = &'a mut dyn FnMut(&World, Entity) -> Option<(f32, f32)>;

/// The directions a `Stack` can go.
pub const DIRECTIONS: [&str; 4] = ["down", "up", "right", "left"];

/// The event sent, about the node that now has the focus, when a person moves it.
pub const MOVED: &str = "ui_moved";
/// The event sent, about the node that has the focus, when the `back` action is pressed.
pub const BACK: &str = "ui_back";
/// The event sent, about a node that is locked, when a person tries to use it.
pub const LOCKED: &str = "ui_locked";

/// The actions the interface reads. Each is optional: one that is not given is never
/// pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// An axis: below -0.5 is left, above 0.5 is right.
    pub x: Option<ActionId>,
    /// An axis: below -0.5 is down, above 0.5 is up.
    pub y: Option<ActionId>,
    /// A button: uses the node that has the focus.
    pub accept: Option<ActionId>,
    /// A button: sends [`BACK`].
    pub back: Option<ActionId>,
    /// A button: the pointer's, which uses the node the pointer is on.
    pub press: Option<ActionId>,
    /// The two axes that say where the pointer is, each -1 to 1 across the frame, x from
    /// the left and y from the bottom.
    pub pointer: Option<(ActionId, ActionId)>,
}

/// The colours a button, a slider or a choice takes as it is used, each `0xRRGGBB`. One
/// that is not given leaves the colour alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Theme {
    /// A node that can be used and is not in use.
    pub normal: Option<i32>,
    /// The node that has the focus.
    pub focus: Option<i32>,
    /// The node that has the focus while it is pressed.
    pub pressed: Option<i32>,
    /// A button that is off.
    pub off: Option<i32>,
    /// A node that is locked and does not have the focus.
    pub locked: Option<i32>,
}

/// When boxes were worked out: the world's lineage, a mark, its names' version, the frame
/// and its safe part.
type PlacedAt = (u64, u64, u64, (f32, f32), [f32; 4]);

/// The components this crate declares.
pub(crate) struct Ids {
    node: ComponentId,
    anchor: ComponentId,
    stack: ComponentId,
    grid: ComponentId,
    button: ComponentId,
    slider: ComponentId,
    choice: ComponentId,
    toggle: ComponentId,
    bar: ComponentId,
    inherit: ComponentId,
    scroll: ComponentId,
    /// A control's own colours as it is used, declared only for a game whose scenes name
    /// one ([`Ui::declare_look`]), so no other game's world has it.
    look: Option<ComponentId>,
    /// The fields the layout reads of every node, by handle (`layout::Fields`).
    fields: layout::Fields,
}

/// A node as [`Ui::tree`] reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    /// The node.
    pub entity: Entity,
    /// The node it is in.
    pub parent: Option<Entity>,
    /// The middle of its box, in the units of its `Transform`.
    pub at: (f32, f32),
    /// The width and height of its box.
    pub size: (f32, f32),
    /// How far the box is turned about its middle, in degrees anticlockwise: its own
    /// `turn` and that of every node it is in.
    pub turn: f32,
    /// It and every node it is in are shown.
    pub shown: bool,
    /// What it is to a person: `"box"`, `"button"`, `"slider"`, `"choice"`, `"toggle"`
    /// or `"bar"`.
    pub kind: &'static str,
    /// Where a slider or a bar stands, a choice's index, whether a toggle is on.
    pub value: Option<Value>,
    /// It has the focus.
    pub focused: bool,
    /// It is a button that is off: not there to be used.
    pub off: bool,
    /// It takes the focus and refuses to be used.
    pub locked: bool,
    /// What it reads: its own `Text`, or that of the entity its `label` names.
    pub text: Option<String>,
}

/// Lays out and drives the interface of a world.
pub struct Ui {
    ids: Ids,
    frame: (f32, f32),
    /// How far in from the frame's left, right, top and bottom its safe part begins, in
    /// its units: a phone's notch, island and home bar ([`Ui::set_safe`]). All 0 on a
    /// desktop and in a run that is given none.
    safe: [f32; 4],
    controls: Controls,
    theme: Theme,
    start: String,
    // Kept between steps so that a step asks for no memory once they have grown.
    placed: Vec<Placed>,
    scratch: Scratch,
    work: widgets::Work,
    /// When `placed` was last worked out and written, and of which world and names
    /// ([`World::lineage`], [`World::mark`], [`World::names_version`]): taken after
    /// this crate's own writes, so what was written since, somebody else wrote. None
    /// when it has to be worked out whatever the world says.
    laid: Option<(u64, u64, u64)>,
    /// When the boxes in `placed` were last worked out (lineage, mark, names, frame and
    /// safe part): a pass asked again with nothing written since that a layout reads
    /// keeps them, as working them out again would come to the same.
    placed_at: Option<PlacedAt>,
    /// The rows of the nodes placed again since the boxes were last written, or all of
    /// them (`whole`), and when they were last written (lineage, mark): what `write`
    /// writes.
    again: Vec<usize>,
    whole: bool,
    written: Option<(u64, u64)>,
}

impl Ui {
    /// Declares the interface's components on `world`. `frame` is the size of the frame
    /// in the units of an entity with `Screen`.
    pub fn new(
        world: &mut World,
        frame: (f32, f32),
        controls: Controls,
        theme: Theme,
    ) -> Result<Self, WorldError> {
        let unit = Range { min: 0.0, max: 1.0, step: None };
        let ids = Ids {
            node: world.declare(
                Schema::new("Node")
                    .entity("parent", "")
                    .field("w", Value::F32(0.0))
                    .field("h", Value::F32(0.0))
                    .field("order", Value::I32(0))
                    .field("shown", Value::Bool(true))
                    .field("focus", Value::Bool(true))
                    .field("min_w", Value::F32(0.0))
                    .field("min_h", Value::F32(0.0))
                    .field("back", Value::Str(String::new()))
                    .field("modal", Value::Bool(false))
                    .field("locked", Value::Bool(false))
                    .entity("up", "")
                    .entity("down", "")
                    .entity("left", "")
                    .entity("right", "")
                    .field("pointer", Value::Bool(true))
                    // Drawn and pressed turned about its middle, with what is in it.
                    .field("turn", Value::F32(0.0))
                    .added("turn"),
            )?,
            anchor: world.declare(
                Schema::new("Anchor")
                    .field("x", Value::F32(0.5))
                    .range("x", unit)
                    .field("y", Value::F32(0.5))
                    .range("y", unit)
                    .field("dx", Value::F32(0.0))
                    .field("dy", Value::F32(0.0))
                    .field("stretch_x", Value::Bool(false))
                    .field("stretch_y", Value::Bool(false))
                    // Placed by the whole frame, under a phone's notch and home bar, in
                    // place of its safe part: a backdrop's. Left out, the safe part.
                    .field("bleed", Value::Bool(false))
                    .added("bleed")
                    // Placed on where a thing of the world is seen, not on what it is in.
                    .entity("to", "")
                    .added("to"),
            )?,
            stack: world.declare(
                Schema::new("Stack")
                    .field("dir", Value::Str("down".to_owned()))
                    .words("dir", &["down", "up", "right", "left"])
                    .field("gap", Value::F32(0.0))
                    .field("pad", Value::F32(0.0))
                    .field("align", Value::F32(0.5))
                    .range("align", unit)
                    // Each child stretched across that does not say its own size that way,
                    // the stack as wide as the widest: CSS's `align-items: stretch`.
                    .field("stretch", Value::Bool(false))
                    .added("stretch")
                    // A side's own padding, 0 or more; below 0, `pad`.
                    .field("pad_left", Value::F32(-1.0))
                    .added("pad_left")
                    .field("pad_right", Value::F32(-1.0))
                    .added("pad_right")
                    .field("pad_top", Value::F32(-1.0))
                    .added("pad_top")
                    .field("pad_bottom", Value::F32(-1.0))
                    .added("pad_bottom"),
            )?,
            grid: world.declare(
                Schema::new("Grid")
                    .field("columns", Value::I32(2))
                    .field("row", Value::F32(0.0))
                    .field("gap", Value::F32(0.0))
                    .field("pad", Value::F32(0.0)),
            )?,
            button: world.declare(
                Schema::new("Button")
                    .field("event", Value::Str(String::new()))
                    .field("off", Value::Bool(false)),
            )?,
            slider: world.declare(
                Schema::new("Slider")
                    .field("value", Value::F32(0.0))
                    .field("min", Value::F32(0.0))
                    .field("max", Value::F32(1.0))
                    .field("step", Value::F32(0.1))
                    .field("event", Value::Str(String::new()))
                    .entity("fill", "")
                    .entity("label", ""),
            )?,
            choice: world.declare(
                Schema::new("Choice")
                    .field("options", Value::Str(String::new()))
                    .field("index", Value::I32(0))
                    .field("event", Value::Str(String::new()))
                    .entity("label", ""),
            )?,
            toggle: world.declare(
                Schema::new("Toggle")
                    .field("on", Value::Bool(false))
                    .field("event", Value::Str(String::new()))
                    .entity("mark", ""),
            )?,
            bar: world.declare(
                Schema::new("Bar")
                    .field("value", Value::F32(0.0))
                    .field("min", Value::F32(0.0))
                    .field("max", Value::F32(1.0))
                    .entity("fill", ""),
            )?,
            inherit: world.declare(
                Schema::new("Inherit")
                    .field("alpha", Value::F32(1.0))
                    .field("x", Value::F32(1.0))
                    .field("y", Value::F32(1.0))
                    .field("turn", Value::F32(0.0))
                    .added("turn")
                    // The rectangle the views it is in leave it, by its middle and size;
                    // a width below 0: none.
                    .field("clip_x", Value::F32(0.0))
                    .added("clip_x")
                    .field("clip_y", Value::F32(0.0))
                    .added("clip_y")
                    .field("clip_w", Value::F32(-1.0))
                    .added("clip_w")
                    .field("clip_h", Value::F32(-1.0))
                    .added("clip_h")
                    // The radius of that rectangle's corners: a view's `Corners`.
                    .field("clip_r", Value::F32(0.0))
                    .added("clip_r"),
            )?,
            scroll: world.declare(
                Schema::new("Scroll")
                    .field("x", Value::F32(0.0))
                    .field("y", Value::F32(0.0))
                    .field("axis", Value::Str("y".to_owned()))
                    .words("axis", &scroll::AXES),
            )?,
            look: None,
            fields: layout::Fields::default(),
        };
        let mut ids = ids;
        ids.fields = layout::Fields::of(world, &ids);
        Ok(Self {
            ids,
            frame,
            safe: [0.0; 4],
            controls,
            theme,
            start: String::new(),
            placed: Vec::new(),
            scratch: Scratch::default(),
            work: widgets::Work::default(),
            laid: None,
            placed_at: None,
            again: Vec::new(),
            whole: true,
            written: None,
        })
    }

    /// Declares `Look`: a control's own colours in each state, which it takes in place of
    /// the theme's. Each colour is `0xRRGGBB`, or -1 for none. Call it only for a game
    /// whose scenes name a `Look`.
    pub fn declare_look(&mut self, world: &mut World) -> Result<(), WorldError> {
        let mut schema = Schema::new("Look");
        for field in ["normal", "focus", "pressed", "off", "text", "text_focus", "text_pressed", "text_off"] {
            schema = schema.color(field, -1);
        }
        // The width of the box's ring (its `Halo.ring_width`) in each state; below 0, none said.
        for field in ["ring", "ring_focus", "ring_pressed", "ring_off"] {
            schema = schema.field(field, Value::F32(-1.0));
        }
        self.ids.look = Some(world.declare(schema.entity("label", ""))?);
        Ok(())
    }

    /// Puts every node where it belongs and gives the focus to the node that should have
    /// it, without reading input: what a world needs when its entities were just made,
    /// and at the end of a step, so that what scripts and animation changed (a menu
    /// shown, a node asked to have the focus) is in that step's picture.
    pub fn settle(&mut self, world: &mut World, measure: Measure) -> Result<(), UiError> {
        if world.is_empty(self.ids.node) {
            return Ok(());
        }
        self.scratch.seen.look(&self.ids, world, self.frame);
        // Nobody wrote to the interface since it was laid out, and nobody asked for the
        // focus: all of this would come to what is there.
        let asked = matches!(world.state(frost_core::UI_FOCUS), Some(frost_core::Data::Table(_)));
        let left = {
            let _span = frost_profile::span("ui.check");
            !asked && self.as_left(world)
        };
        if left {
            // A tween is nothing a layout reads, and may be new all the same.
            return layout::steady(world, &self.placed);
        }
        let _span = frost_profile::span("ui.place");
        self.laid = None;
        self.place(world, measure)?;
        widgets::drive(&self.ids, world, &self.placed, None, &self.theme, &self.start, &mut self.work);
        if asked {
            self.reveal(world, None);
        }
        widgets::show(&self.ids, world, &self.placed)?;
        self.place(world, measure)?;
        layout::steady(world, &self.placed)?;
        self.write(world);
        self.laid = Some((world.lineage(), world.mark(), world.names_version()));
        self.applied();
        Ok(())
    }

    /// Whether the interface is as this crate last left it: nothing a layout reads or
    /// writes was written since by anybody else, so the boxes kept are the boxes a new
    /// layout would work out, and everything it would write is written.
    ///
    /// The interface's own components are asked by column. Those it shares with the
    /// rest of a game (a physics body's `Transform` is written every step) are asked
    /// by row: only a node's count. So do the words, a `Text` and what says how big they
    /// are, its `Font` and its `Wrap`: a node's count, and the label a choice or a slider
    /// names, which need not be a node and is written by the interface. A number floating
    /// over the world, or a game's own words on the screen, written every step, leaves the
    /// interface as it was. (A game's fonts are loaded before its first layout.)
    fn as_left(&self, world: &World) -> bool {
        let Some((_, mark, _)) = self
            .laid
            .filter(|&(lineage, _, names)| (lineage, names) == (world.lineage(), world.names_version()))
        else {
            return false;
        };
        self.scratch.seen.moved.is_empty() && self.left_since(world, mark, false)
    }

    /// Works the boxes out into `placed`, unless they were worked out in this world with
    /// nothing a layout reads written since (`left_since`, with `Corners`, which a view's
    /// clip is rounded by): the second pass of a step that changed nothing in between.
    fn place(&mut self, world: &World, measure: Measure) -> Result<(), UiError> {
        let now = (world.lineage(), world.names_version(), self.frame, self.safe);
        if let Some((lineage, mark, names, frame, safe)) = self.placed_at {
            if (lineage, names, frame, safe) == now {
                if self.scratch.seen.moved.is_empty() && self.left_since(world, mark, true) {
                    return Ok(());
                }
                // Only some nodes changed: those and what they reach are placed again.
                if let Some(dirty) = self.dirty_since(world, mark) {
                    let area = (self.frame, self.safe);
                    self.placed_at = None;
                    if layout::place_some(
                        &self.ids,
                        world,
                        area,
                        &mut self.placed,
                        &mut self.scratch,
                        &dirty,
                        &mut *measure,
                    )? {
                        self.again.extend_from_slice(&self.scratch.again);
                        let count = dirty.written.len() + dirty.transformed.len() + dirty.faded.len();
                        frost_profile::count("ui.moved", count as u64);
                        self.placed_at = Some((now.0, world.mark(), now.1, now.2, now.3));
                        self.scratch.seen.moved.clear();
                        return Ok(());
                    }
                }
            }
        }
        self.placed_at = None;
        self.whole = true;
        frost_profile::count("ui.whole", 1);
        frost_profile::work("ui.relaid", world.len(self.ids.node) as u64);
        layout::place(
            &self.ids,
            world,
            (self.frame, self.safe),
            &mut self.placed,
            &mut self.scratch,
            measure,
        )?;
        self.placed_at = Some((now.0, world.mark(), now.1, now.2, now.3));
        self.scratch.seen.moved.clear();
        Ok(())
    }

    /// What was written since `mark` that only some nodes' boxes depend on
    /// (`layout::Dirty`), when nothing was that a whole layout reads otherwise: the tree,
    /// a stack's, a grid's or a view's fields, a text style or its breaking, how an
    /// anchor stretches or bleeds, a component taken off a node, or the words of a node
    /// sized by them. None then: the whole interface is laid out.
    fn dirty_since(&self, world: &World, mark: u64) -> Option<layout::Dirty> {
        let ids = &self.ids;
        let unchanged =
            |component: ComponentId, field: &str| world.version(component, field).is_none_or(|v| v <= mark);
        let tree = world.rows_version(ids.node) <= mark
            && unchanged(ids.node, "parent")
            && unchanged(ids.node, "order");
        let anchor = world.rows_version(ids.anchor) <= mark
            && ["stretch_x", "stretch_y", "bleed"].iter().all(|field| unchanged(ids.anchor, field));
        let font = ["Font", "Wrap"].map(|name| world.component(name));
        let others = [Some(ids.stack), Some(ids.grid), font[0], font[1]];
        if !tree || !anchor || others.into_iter().flatten().any(|c| world.component_version(c) > mark) {
            return None;
        }
        // A view scrolled (its `x` or `y`, nothing else of its `Scroll`) is a written node:
        // read and sized again, and all it holds placed again by its new offset, none of it
        // measured or sized again.
        if world.rows_version(ids.scroll) > mark || !unchanged(ids.scroll, "axis") {
            return None;
        }
        let rows = |component: Option<ComponentId>| -> Vec<usize> {
            let Some(component) = component else { return Vec::new() };
            world.written_since(component, mark).filter_map(|entity| world.row(entity, ids.node)).collect()
        };
        // Taken off some thing: which, the layout finds by what it kept (`Dirty::lost`).
        let lost = |name: &str| world.component(name).is_some_and(|c| world.lost_since(c, mark));
        if lost("Text") {
            return None;
        }
        // A node's words reach only it: its size, when its words give it one.
        let mut written = rows(Some(ids.node));
        written.extend(rows(Some(ids.anchor)));
        written.extend(rows(world.component("Text")));
        written.extend(rows(Some(ids.scroll)));
        // A node whose thing is seen elsewhere (`Anchor.to`).
        written.extend_from_slice(&self.scratch.seen.moved);
        let transformed = rows(world.component("Transform"));
        let mut faded = Vec::new();
        for name in ["Opacity", "Scale", "Corners"] {
            faded.extend(rows(world.component(name)));
        }
        let lost = ["Transform", "Opacity", "Scale", "Corners"].iter().any(|name| lost(name));
        Some(layout::Dirty { written, transformed, faded, lost })
    }

    /// Whether nothing a layout reads or writes was written since `mark` (`as_left`);
    /// with `corners`, a `Corners` of a node's too.
    fn left_since(&self, world: &World, mark: u64, corners: bool) -> bool {
        self.left_but(world, mark, corners, &[])
    }

    /// Writes what the boxes say into the world (`layout::apply`): of the nodes placed
    /// again since it last did and those whose fields it writes somebody else wrote since,
    /// or of every node after a whole layout, in another world, or when a node's `Inherit`
    /// was taken off (it is given one again). A node that lost a `Transform`, a `Rect` or a
    /// `Sprite` has nothing of it written.
    fn write(&mut self, world: &mut World) {
        // Laid out: every node's box is as worked out now (`ui.written` counts those written).
        frost_profile::count("ui.laid", self.placed.len() as u64);
        let written = ["Transform", "Rect", "Sprite"].map(|name| world.component(name));
        let fields = written.into_iter().flatten().chain([self.ids.inherit]);
        let all = self.whole
            || !self.written.is_some_and(|(lineage, mark)| {
                lineage == world.lineage() && !world.lost_since(self.ids.inherit, mark)
            });
        let mut again = std::mem::take(&mut self.again);
        if all {
            layout::apply(&self.ids, world, &self.placed, None);
        } else {
            let mark = self.written.map_or(0, |(_, mark)| mark);
            let node = self.ids.node;
            for component in fields {
                again.extend(
                    world.written_since(component, mark).filter_map(|entity| world.row(entity, node)),
                );
            }
            again.sort_unstable();
            again.dedup();
            layout::apply(&self.ids, world, &self.placed, Some(&again));
        }
        again.clear();
        (self.again, self.whole) = (again, false);
        self.written = Some((world.lineage(), world.mark()));
    }

    /// The boxes were just written into the world: what was written is what they say, so
    /// the boxes stand as worked out as of now (the mark of `laid`).
    fn applied(&mut self) {
        if let (Some(placed), Some((lineage, mark, names))) = (self.placed_at.as_mut(), self.laid) {
            if (placed.0, placed.2) == (lineage, names) {
                placed.1 = mark;
            }
        }
    }

    /// `left_since`, leaving out the components of `but`.
    fn left_but(&self, world: &World, mark: u64, corners: bool, but: &[ComponentId]) -> bool {
        let ids = &self.ids;
        let own = [
            Some(ids.node),
            Some(ids.anchor),
            Some(ids.stack),
            Some(ids.grid),
            Some(ids.button),
            Some(ids.slider),
            Some(ids.choice),
            Some(ids.toggle),
            Some(ids.bar),
            Some(ids.inherit),
            Some(ids.scroll),
        ];
        let shared =
            ["Transform", "Rect", "Sprite", "Opacity", "Scale", if corners { "Corners" } else { "Scale" }]
                .map(|name| world.component(name));
        let words = ["Text", "Font", "Wrap"].map(|name| world.component(name));
        // The names a choice or a slider gives its label: an entity the interface writes.
        let labelled = |entity| {
            world.name_of(entity).is_some_and(|name| {
                [ids.choice, ids.slider].into_iter().any(|widget| {
                    world
                        .column_str(widget, "label")
                        .is_some_and(|labels| labels.iter().any(|label| label == name))
                })
            })
        };
        let left = |component: ComponentId, counts: &dyn Fn(Entity) -> bool| {
            world.component_version(component) <= mark
                || !(world.lost_since(component, mark) || world.written_since(component, mark).any(counts))
        };
        own.into_iter()
            .flatten()
            .filter(|component| !but.contains(component))
            .all(|component| world.component_version(component) <= mark)
            && shared
                .into_iter()
                .flatten()
                .all(|component| left(component, &|entity| world.has(entity, ids.node)))
            && words
                .into_iter()
                .flatten()
                .all(|component| left(component, &|entity| world.has(entity, ids.node) || labelled(entity)))
    }

    /// One fixed step: nodes are laid out, player 0's input moves the focus and uses the
    /// node that has it, and what changed is laid out again. Entities are taken in the
    /// order the world keeps them, so the same world steps the same way everywhere.
    /// The events a use sends are this step's: scripts that run after read them.
    ///
    /// A world with no `Node` is left exactly as it is.
    ///
    /// The answer is whether the pointer's press is the interface's this step: it began
    /// on a node's box, or while a modal node was shown. What runs after should not take
    /// that press for its own.
    pub fn step(&mut self, world: &mut World, input: &InputFrame, measure: Measure) -> Result<bool, UiError> {
        if world.is_empty(self.ids.node) {
            return Ok(false);
        }
        self.scratch.seen.look(&self.ids, world, self.frame);
        // The boxes kept are still the boxes, unless somebody wrote to the interface.
        let left = {
            let _span = frost_profile::span("ui.check");
            self.as_left(world)
        };
        if !left {
            let _span = frost_profile::span("ui.place");
            self.laid = None;
            self.place(world, measure)?;
        }
        let held = self.held(input);
        self.work.fired.clear();
        let (ids, placed) = (&self.ids, &self.placed);
        let drive = frost_profile::span("ui.drive");
        let before = focus::focused(world);
        let taken = widgets::drive(ids, world, placed, Some(&held), &self.theme, &self.start, &mut self.work);
        // A direction that brings the focus to a node out of sight brings it into sight.
        if held.dir != (0, 0) {
            self.reveal(world, before);
        }
        drop(drive);
        // And they stay so when using the interface changed nothing either.
        let done = {
            let _span = frost_profile::span("ui.check");
            self.laid.is_some() && self.as_left(world)
        };
        if !done {
            self.laid = None;
            widgets::show(&self.ids, world, &self.placed)?;
        }
        for (name, entity, value) in self.work.fired.drain(..) {
            let id = world.declare_event(&name);
            world.send(id, Some(entity), value);
        }
        if !done {
            self.place(world, measure)?;
            layout::steady(world, &self.placed)?;
            self.write(world);
            self.laid = Some((world.lineage(), world.mark(), world.names_version()));
            self.applied();
        } else {
            layout::steady(world, &self.placed)?;
        }
        Ok(taken)
    }

    /// Says how far in from the frame's left, right, top and bottom its safe part begins,
    /// in its units: a node anchored to the frame (with no parent) is placed by that part,
    /// clear of a phone's notch and home bar, unless its `Anchor` says `bleed`. The next
    /// pass lays the interface out again.
    pub fn set_safe(&mut self, safe: [f32; 4]) {
        if self.safe != safe {
            self.safe = safe;
            self.laid = None;
        }
    }

    /// Says how large the world's frame is in world units (the window's), when the
    /// interface's own units are others (`[ui] fit`): a node anchored `to` a thing is
    /// placed where the camera shows the thing on that frame, in the interface's units.
    /// The same as the interface's frame until said.
    pub fn set_world_frame(&mut self, size: (f32, f32)) {
        self.scratch.seen.world = Some(size);
    }

    /// Names the node that takes the focus when nothing has it and that node can: the
    /// first button of a menu, say. Without one, or when it cannot, the highest usable
    /// node does.
    pub fn start_at(&mut self, name: &str) {
        name.clone_into(&mut self.start);
    }

    /// The action whose press [`Ui::step`] may answer for.
    pub fn press(&self) -> Option<ActionId> {
        self.controls.press
    }

    /// Every node as it would be laid out now, in the order the world keeps them: what
    /// an editor or a test reads to see the interface without a picture. Nothing in
    /// the world is changed.
    pub fn tree(&mut self, world: &World, measure: Measure) -> Result<Vec<Branch>, UiError> {
        if world.is_empty(self.ids.node) {
            return Ok(Vec::new());
        }
        self.scratch.seen.look(&self.ids, world, self.frame);
        layout::place(
            &self.ids,
            world,
            (self.frame, self.safe),
            &mut self.placed,
            &mut self.scratch,
            measure,
        )?;
        // The boxes were worked out afresh: the next write writes every node.
        self.whole = true;
        let focused = focus::focused(world);
        let branch = |node: &Placed| {
            let (kind, value) = widgets::kind(&self.ids, world, node.entity);
            Branch {
                entity: node.entity,
                parent: node.parent.map(|parent| self.placed[parent].entity),
                at: (node.x, node.y),
                size: (node.w, node.h),
                turn: node.turn,
                shown: node.shown,
                kind,
                value,
                focused: focused == Some((node.entity.index(), node.entity.generation())),
                off: kind == "button" && widgets::flag(world, node.entity, self.ids.button, "off"),
                locked: widgets::flag(world, node.entity, self.ids.node, "locked"),
                text: widgets::reads(&self.ids, world, node.entity),
            }
        };
        Ok(self.placed.iter().map(branch).collect())
    }

    /// The node a press of the pointer is on as `input` holds it: the frontmost shown
    /// node with a box that takes the pointer there, as [`Ui::step`] looks, else the modal
    /// node that keeps the interface to itself. What a step that answered true took the
    /// press for; read after it, with the boxes it left.
    #[cfg(feature = "asks")]
    #[inline]
    pub fn under(&self, world: &World, input: &InputFrame) -> Option<Entity> {
        let parts = (world.component("Screen"), world.component("Mask"));
        let on = |pointer| {
            self.placed.iter().rev().find(|node| {
                node.shown
                    && node.w > 0.0
                    && node.h > 0.0
                    && node.holds(pointer)
                    && widgets::pointed(&self.ids, world, &self.placed, parts, node.entity, pointer)
            })
        };
        let front = self.held(input).pointer.and_then(on).map(|node| node.entity);
        front.or_else(|| self.modal(world))
    }

    /// The shown node that keeps the interface to itself, when one does: the modal node
    /// that [`Ui::tree`]'s nodes are used under.
    pub fn modal(&self, world: &World) -> Option<Entity> {
        focus::modal(&self.ids, world, &self.placed).map(|at| self.placed[at].entity)
    }

    /// Brings the node with the focus into sight in the views it is in, when it is not
    /// the node that had it `before`.
    fn reveal(&self, world: &mut World, before: Option<focus::Id>) {
        let now = focus::focused(world).filter(|now| Some(*now) != before);
        let at = now.and_then(|now| self.placed.iter().position(|node| focus::id(node.entity) == now));
        if let Some(at) = at.filter(|_| !world.is_empty(self.ids.scroll)) {
            scroll::reveal(&self.ids, world, &self.placed, at);
        }
    }

    /// What player 0 holds of the interface's actions this step.
    fn held(&self, input: &InputFrame) -> widgets::Held {
        let get = |action: Option<ActionId>| action.map_or(0.0, |action| input.get(PlayerId(0), action));
        let side = |value: f32| i32::from(value > 0.5) - i32::from(value < -0.5);
        let controls = &self.controls;
        // A stick pushed both ways goes the way it is pushed further.
        let (x, y) = (get(controls.x), get(controls.y));
        let dir = match (side(x), side(y)) {
            (across, up) if across != 0 && up != 0 && x.abs() > y.abs() => (across, 0),
            (across, up) if across != 0 && up != 0 && y.abs() > x.abs() => (0, up),
            both => both,
        };
        widgets::Held {
            dir,
            accept: get(controls.accept) > 0.5,
            back: get(controls.back) > 0.5,
            press: get(controls.press) > 0.5,
            pointer: controls.pointer.map(|(x, y)| {
                ((get(Some(x)) + 1.0) / 2.0 * self.frame.0, (get(Some(y)) + 1.0) / 2.0 * self.frame.1)
            }),
        }
    }
}

/// An entity as a message names it: its name, or its slot and generation.
pub(crate) fn called(world: &World, entity: Entity) -> String {
    match world.name_of(entity) {
        Some(name) => format!("`{name}`"),
        None => format!("the entity e{}.{}", entity.index(), entity.generation()),
    }
}

/// A number field of an entity that has the component.
pub(crate) fn number(world: &World, entity: Entity, component: ComponentId, field: &str) -> f32 {
    match world.get(entity, component, field) {
        Ok(Value::F32(number)) => number,
        _ => 0.0,
    }
}

/// A whole number field of an entity that has the component.
pub(crate) fn whole(world: &World, entity: Entity, component: ComponentId, field: &str) -> i32 {
    match world.get(entity, component, field) {
        Ok(Value::I32(number)) => number,
        _ => 0,
    }
}

/// A text field of an entity that has the component.
pub(crate) fn text<'w>(world: &'w World, entity: Entity, component: ComponentId, field: &str) -> &'w str {
    // Read in place: a layout and a step ask it of every node they look at, and
    // `World::get` would copy the words each time.
    let column = world.column_str(component, field);
    column.zip(world.row(entity, component)).map_or("", |(texts, at)| texts[at].as_str())
}

/// Writes a field this crate has checked is there and of this type, and only when the
/// value is another: a write marks the component as changed.
pub(crate) fn write(world: &mut World, entity: Entity, component: ComponentId, field: &str, value: Value) {
    if world.get(entity, component, field).as_ref() != Ok(&value) {
        // The entity, the component and the field's type were all checked by the caller.
        let _ = world.set(entity, component, field, value);
    }
}
