//! The game's interface behind one small type: its nodes laid out and driven, in a
//! program built with it, and nothing in one built without.

use std::path::Path;

#[cfg(any(feature = "ui", feature = "protocol"))]
use frost_core::PlayerId;
use frost_core::{InputFrame, InputMap, World};

#[cfg(feature = "ui")]
use super::has_node;
use super::Painter;
use crate::error::RemoteError;
use crate::project::Project;

/// How far a screen reaches past the sides of a frame that keeps its shape on it
/// (`Session::beyond`), in the frame's units: left, right, top and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Beyond {
    /// To where the screen's safe part ends.
    pub(crate) safe: [f32; 4],
    /// To the screen's own edges.
    pub(crate) whole: [f32; 4],
}

impl Beyond {
    /// The width and height of the screen's safe part.
    pub(crate) fn size(&self, frame: (f32, f32)) -> (f32, f32) {
        let [left, right, top, bottom] = self.safe;
        (frame.0 + left + right, frame.1 + top + bottom)
    }

    /// A place -1 to 1 across and up the frame as one across and up the screen's safe part.
    pub(crate) fn across(&self, frame: (f32, f32), (x, y): (f32, f32)) -> (f32, f32) {
        let [left, _, _, bottom] = self.safe;
        let (wide, tall) = self.size(frame);
        let of = |at: f32, frame: f32, before: f32, all: f32| {
            ((at + 1.0) / 2.0 * frame + before) / all * 2.0 - 1.0
        };
        (of(x, frame.0, left, wide), of(y, frame.1, bottom, tall))
    }
}

/// The game's interface: its nodes, laid out and driven by the actions the project names.
/// It is there only in a game that has one, so a game without sees none of its components.
pub(crate) struct Interface {
    #[cfg(feature = "ui")]
    ui: Option<frost_ui::Ui>,
    #[cfg(feature = "ui")]
    made: Option<(frost_ui::Controls, frost_ui::Theme, String)>,
    /// The interface's units to one of the frame's (`[ui] fit`; 1 with none).
    #[cfg(feature = "ui")]
    scale: f32,
    /// Whether `Look` is declared.
    #[cfg(feature = "ui")]
    looks: bool,
    /// The players whose press of the pointer the last step's interface took, each with the
    /// node it is on (`Ui::under`): what `blame.input` is told after each step.
    #[cfg(all(feature = "ui", feature = "protocol"))]
    took: Vec<(PlayerId, Option<frost_core::Entity>)>,
}

impl Interface {
    /// The interface of a project, not yet in any world: the actions its `[ui]` table
    /// names in `map`. A program built without the interface takes a project that has no
    /// such table.
    pub(crate) fn new(project: &Project, map: &InputMap, path: &Path) -> Result<Self, RemoteError> {
        #[cfg(feature = "ui")]
        {
            let _ = path;
            let spec = project.ui.clone().unwrap_or_default();
            let action = |name: &String| map.action(name);
            let controls = frost_ui::Controls {
                x: action(&spec.x),
                y: action(&spec.y),
                accept: action(&spec.accept),
                back: action(&spec.back),
                press: action(&spec.press),
                pointer: project.pointer.as_ref().and_then(|pointer| {
                    Some((PlayerId(pointer.player), map.action(&pointer.x)?, map.action(&pointer.y)?))
                }),
            };
            let [normal, focus, pressed, off, locked] = spec.theme;
            let theme = frost_ui::Theme { normal, focus, pressed, off, locked };
            Ok(Self {
                ui: None,
                made: Some((controls, theme, spec.start)),
                scale: 1.0,
                looks: false,
                #[cfg(feature = "protocol")]
                took: Vec::new(),
            })
        }
        #[cfg(not(feature = "ui"))]
        {
            let _ = map;
            match project.ui {
                None => Ok(Self {}),
                Some(_) => Err(RemoteError::NoUi { path: path.to_owned() }),
            }
        }
    }

    /// Declares the interface's components in `world`, once, if the project has a
    /// `[ui]` table or one of these scene texts gives an entity a `Node`. Called before
    /// each scene is loaded, so a scene that uses them finds them.
    pub(crate) fn declare<'a>(
        &mut self,
        world: &mut World,
        project: &Project,
        #[cfg_attr(feature = "ui", allow(unused_mut))] mut texts: impl Iterator<Item = &'a String>,
    ) -> Result<(), frost_core::WorldError> {
        #[cfg(feature = "ui")]
        let texts: Vec<&String> = texts.collect();
        #[cfg(feature = "ui")]
        if self.ui.is_none() && (project.ui.is_some() || texts.iter().any(|text| has_node(text))) {
            if let Some((controls, theme, start)) = self.made.take() {
                let mut frame = (project.size.0 as f32, project.size.1 as f32);
                if let Some(fit) = project.ui.as_ref().map(|ui| ui.fit).filter(|fit| *fit > 0) {
                    // The interface's own units: its design height, the insets with it.
                    self.scale = fit as f32 / frame.1;
                    frame = (frame.0 * self.scale, fit as f32);
                }
                let mut ui = frost_ui::Ui::new(world, frame, controls, theme)?;
                // What a node anchored to a thing of the world sees it on.
                ui.set_world_frame((project.size.0 as f32, project.size.1 as f32));
                ui.start_at(&start);
                self.ui = Some(ui);
                self.set_safe(project.safe);
            }
        }
        // A control's own colours (UI 2's state classes): only in a game whose scenes give one.
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            if !self.looks && texts.iter().any(|text| crate::parts::has_key(text, "Look")) {
                ui.declare_look(world)?;
                self.looks = true;
            }
        }
        #[cfg(not(feature = "ui"))]
        let _ = (world, project, texts.next());
        Ok(())
    }

    /// Says how far in from the frame's left, right, top and bottom its safe part begins,
    /// in the frame's units: anchored nodes keep clear of it, laid out again at the next
    /// pass when it changed.
    pub(crate) fn set_safe(&mut self, safe: [f32; 4]) {
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            ui.set_safe(safe.map(|inset| inset * self.scale));
        }
        #[cfg(not(feature = "ui"))]
        let _ = safe;
    }

    /// Lays the interface out for this program's screen, which shows `beyond` more than the
    /// frame, or nothing more: where [`Interface::on_screen`] has it.
    pub(crate) fn widen(
        &mut self,
        world: &World,
        painter: &mut Painter,
        beyond: Option<Beyond>,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            let sides = |sides: [f32; 4]| sides.map(|side| side * self.scale);
            ui.set_beyond(beyond.map(|it| frost_ui::Beyond { safe: sides(it.safe), whole: sides(it.whole) }));
            let measure = &mut |world: &World, entity| painter.measure(world, entity);
            ui.widen(world, measure).map_err(RemoteError::Ui)?;
        }
        #[cfg(not(feature = "ui"))]
        let _ = (world, painter, beyond);
        Ok(())
    }

    /// Lends the world to `look` with the interface's nodes where this screen shows them.
    pub(crate) fn on_screen<R>(&mut self, world: &mut World, look: impl FnOnce(&mut World) -> R) -> R {
        #[cfg(feature = "ui")]
        if let Some(elsewhere) = self.ui.as_mut().and_then(frost_ui::Ui::elsewhere) {
            return world.drawn_elsewhere(elsewhere, look);
        }
        look(world)
    }

    /// The next picture is of the frame alone, its nodes where the world has them.
    pub(crate) fn in_place(&mut self, world: &mut World) {
        #[cfg(feature = "ui")]
        if let Some(elsewhere) = self.ui.as_mut().and_then(frost_ui::Ui::elsewhere) {
            world.in_place(elsewhere);
        }
        #[cfg(not(feature = "ui"))]
        let _ = world;
    }

    /// The pointer's place in the frame for one at `at` on this screen, both -1 to 1 across
    /// and up the frame, and the node it is on (`frost_ui::Ui::taken_back`).
    pub(crate) fn taken_back(
        &self,
        world: &World,
        player: frost_core::PlayerId,
        at: (f32, f32),
        held: Option<Option<frost_core::Entity>>,
    ) -> ((f32, f32), Option<frost_core::Entity>) {
        #[cfg(feature = "ui")]
        if let Some(ui) = &self.ui {
            return ui.taken_back(world, player, at, held);
        }
        let _ = (world, player, held);
        ((at.0.clamp(-1.0, 1.0), at.1.clamp(-1.0, 1.0)), None)
    }

    /// The interface stage of a step. A press of a player's pointer that began on their
    /// interface is taken out of `input`, so the scripts that run next do not read it.
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        input: &mut InputFrame,
        painter: &mut Painter,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            let measure = &mut |world: &World, entity| painter.measure(world, entity);
            let taken = ui.step(world, input, measure).map_err(RemoteError::Ui)?;
            for player in (0..16).filter(|player| taken & 1 << player != 0).map(PlayerId) {
                #[cfg(feature = "protocol")]
                self.took.push((player, ui.under(world, input, player)));
                if let Some(press) = ui.press() {
                    input.set(player, press, 0.0);
                }
            }
        }
        #[cfg(not(feature = "ui"))]
        let _ = (world, input, painter);
        Ok(())
    }

    /// The players whose press the interface took in the step that just ran, and the node
    /// each is on: told once, so a step whose interface did not run tells nothing.
    #[cfg(feature = "protocol")]
    pub(crate) fn took(&mut self) -> Vec<(PlayerId, Option<frost_core::Entity>)> {
        #[cfg(feature = "ui")]
        return std::mem::take(&mut self.took);
        #[cfg(not(feature = "ui"))]
        Vec::new()
    }

    /// The action whose press of the pointer the interface takes, when it has one.
    pub(crate) fn press(&self) -> Option<frost_core::ActionId> {
        #[cfg(feature = "ui")]
        return self.ui.as_ref().and_then(frost_ui::Ui::press);
        #[cfg(not(feature = "ui"))]
        None
    }

    /// Lays out a world whose entities were just made or changed, and gives the focus
    /// to the node that should have it, so that the next picture has both; refuses a
    /// world whose nodes cannot be laid out. The painter says how big a text is drawn.
    pub(crate) fn settle(&mut self, world: &mut World, painter: &mut Painter) -> Result<(), RemoteError> {
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            world.writing(crate::blame::of_stage(crate::schedule::Stage::Ui));
            let measure = &mut |world: &World, entity| painter.measure(world, entity);
            ui.settle(world, measure).map_err(RemoteError::Ui)?;
        }
        #[cfg(not(feature = "ui"))]
        let _ = (world, painter);
        Ok(())
    }

    /// Every node as it is laid out now, for `ui.tree`, with `player`'s focus, and the modal
    /// node that has their interface when one does.
    #[cfg(feature = "protocol")]
    pub(crate) fn tree(
        &mut self,
        world: &World,
        player: PlayerId,
        painter: &mut Painter,
    ) -> Result<(Vec<Leaf>, Option<frost_core::Entity>), RemoteError> {
        #[cfg(feature = "ui")]
        if let Some(ui) = &mut self.ui {
            let measure = &mut |world: &World, entity| painter.measure(world, entity);
            let branches = ui.tree(world, player, measure).map_err(RemoteError::Ui)?;
            let leaf = |branch: frost_ui::Branch| Leaf {
                entity: branch.entity,
                parent: branch.parent,
                at: branch.at,
                size: branch.size,
                turn: branch.turn,
                shown: branch.shown,
                kind: branch.kind,
                value: branch.value,
                focused: branch.focused,
                off: branch.off,
                locked: branch.locked,
                text: branch.text,
            };
            return Ok((branches.into_iter().map(leaf).collect(), ui.modal(world, player)));
        }
        let _ = (world, player, painter);
        Ok((Vec::new(), None))
    }
}

/// A node as `ui.tree` answers it: `frost_ui`'s own report, kept out of the rest of this
/// crate so that a program built without the interface answers an empty tree.
#[cfg(feature = "protocol")]
pub(crate) struct Leaf {
    pub(crate) entity: frost_core::Entity,
    pub(crate) parent: Option<frost_core::Entity>,
    pub(crate) at: (f32, f32),
    pub(crate) size: (f32, f32),
    pub(crate) turn: f32,
    pub(crate) shown: bool,
    pub(crate) kind: &'static str,
    pub(crate) value: Option<frost_core::Value>,
    pub(crate) focused: bool,
    pub(crate) off: bool,
    pub(crate) locked: bool,
    pub(crate) text: Option<String>,
}
