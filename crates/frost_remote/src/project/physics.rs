//! The `[physics]` table of a project file: gravity, the size of a metre, the solver's
//! sub-steps and, in 3D, its worker threads. A 2D game's physics is Box2D's and a
//! 3D game's (`space = "3d"`) Jolt's: the keys mean the same, with a third side to
//! gravity, and the defaults are each one's.

use super::{find, Item, Project, ProjectError, Reader};

/// What a project sets about its physics: the `[physics]` table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Physical {
    /// What pulls on dynamic bodies, in world units a second squared: x, y and, in 3D, z.
    pub(crate) gravity: [f32; 3],
    /// How many world units are a metre to the simulation.
    pub(crate) unit: f32,
    /// How many smaller steps the solver takes inside one fixed step (in 3D: how many
    /// times collisions are looked for).
    pub(crate) substeps: u32,
    /// In 3D, how many worker threads a step's jobs run on (0: the stepping thread).
    pub(crate) threads: u32,
    /// The `[navigation]` table: how many world units a cell of the grid paths are found
    /// on is across, how far an agent's middle stays from a collider, and how many cells
    /// the searches of one step may look at.
    pub(crate) nav: (f32, f32, u32),
    /// What a 3D game's `[navigation]` says besides: how tall an agent is, the highest
    /// step it climbs and the steepest ground it walks, in degrees.
    pub(crate) agent: (f32, f32, f32),
    /// Whether the file has a `[navigation]` table: a 3D game with one has the mesh
    /// paths are found on.
    pub(crate) navigated: bool,
}

impl Physical {
    /// A 2D game's physics when its table leaves a key out.
    pub(crate) const PLANE: Self = Self {
        gravity: [0.0, -980.0, 0.0],
        unit: 32.0,
        substeps: 4,
        threads: 0,
        nav: (8.0, 8.0, 4096),
        agent: (0.0, 0.0, 0.0),
        navigated: false,
    };
    /// A 3D game's: a world unit is a metre, and collisions are looked for once a step.
    pub(crate) const SPACE: Self = Self {
        gravity: [0.0, -9.81, 0.0],
        unit: 1.0,
        substeps: 1,
        threads: 0,
        nav: (0.2, 0.3, 4096),
        agent: (1.8, 0.45, 40.0),
        navigated: false,
    };
}

impl Reader<'_> {
    /// Reads the `[physics]` table into `project`, whose `space` is read already.
    pub(super) fn physics(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let physics = self.table("physics", item)?;
        project.physical = true;
        let three = project.space == frost_core::Space::Three;
        project.physics = if three { Physical::SPACE } else { Physical::PLANE };
        self.only(physics, "physics.", &super::keys::names(super::keys::physics(three)))?;
        if let Some(item) = find(physics, "gravity") {
            let sides = if three { 3 } else { 2 };
            let expected =
                if three { "a list of three numbers: [x, y, z]" } else { "a list of two numbers: [x, y]" };
            let pull = item.get_ref().as_array().filter(|pull| pull.len() == sides);
            let pull = pull.ok_or_else(|| self.wrong("physics.gravity", expected, item))?;
            for (at, side) in pull.iter().enumerate() {
                project.physics.gravity[at] = self.number(&format!("physics.gravity[{at}]"), side)?;
            }
        }
        if let Some(item) = find(physics, "unit") {
            let unit = self.number("physics.unit", item)?;
            if unit < 1.0 {
                return Err(ProjectError::BadValue {
                    path: "physics.unit".to_owned(),
                    problem: format!("is {unit}, but it is how many world units a metre is: 1 or more."),
                    line: self.line(item.span().start),
                });
            }
            project.physics.unit = unit;
        }
        if let Some(item) = find(physics, "substeps") {
            project.physics.substeps = self.whole("physics.substeps", item, 1, 16, "the sub-steps")? as u32;
        }
        if let Some(item) = find(physics, "threads") {
            project.physics.threads =
                self.whole("physics.threads", item, 0, 16, "the worker threads")? as u32;
        }
        Ok(())
    }

    /// Reads the `[navigation]` table into `project`: a game with one has the physics,
    /// which bakes the grid from its colliders. Read after `[physics]`.
    pub(super) fn navigation(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let navigation = self.table("navigation", item)?;
        if !project.physical {
            let three = project.space == frost_core::Space::Three;
            project.physics = if three { Physical::SPACE } else { Physical::PLANE };
        }
        project.physical = true;
        project.physics.navigated = true;
        let three = project.space == frost_core::Space::Three;
        self.only(navigation, "navigation.", &super::keys::names(super::keys::navigation(three)))?;
        let sized = |name: &str, least: f32, what: &str| -> Result<Option<f32>, ProjectError> {
            let Some(item) = find(navigation, name) else { return Ok(None) };
            let path = format!("navigation.{name}");
            let given = self.number(&path, item)?;
            match given >= least && given <= 1_000_000.0 {
                true => Ok(Some(given)),
                false => Err(ProjectError::BadValue {
                    path,
                    problem: format!("is {given}, but it is {what}, in world units: {least} or more."),
                    line: self.line(item.span().start),
                }),
            }
        };
        let nav = &mut project.physics.nav;
        nav.0 = sized("cell", 0.015_625, "how far across a cell of the grid is")?.unwrap_or(nav.0);
        nav.1 = sized("radius", 0.0, "how far an agent's middle stays from a collider")?.unwrap_or(nav.1);
        if let Some(item) = find(navigation, "budget") {
            let budget =
                self.whole("navigation.budget", item, 1, 1_048_576, "what a step's searches look at")?;
            nav.2 = budget as u32;
        }
        // Only a 3D game's table has these (`keys::navigation`).
        let agent = &mut project.physics.agent;
        agent.0 = sized("height", 0.0, "how tall an agent is")?.unwrap_or(agent.0);
        agent.1 = sized("climb", 0.0, "the highest step an agent climbs")?.unwrap_or(agent.1);
        if let Some(item) = find(navigation, "slope") {
            let slope = self.number("navigation.slope", item)?;
            if !(0.0..90.0).contains(&slope) {
                return Err(ProjectError::BadValue {
                    path: "navigation.slope".to_owned(),
                    problem: format!("is {slope}, but it is the steepest ground an agent walks, in degrees from level: 0 or more and less than 90."),
                    line: self.line(item.span().start),
                });
            }
            agent.2 = slope;
        }
        Ok(())
    }
}
