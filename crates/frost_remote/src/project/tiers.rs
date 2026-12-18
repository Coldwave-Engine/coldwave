//! The `[tiers]` table of a project file: the game's quality tiers, each a name and the
//! keys it writes otherwise than the file does. A tier adds no setting of its own: each
//! of its keys is one the file has without it (`[window] fps`, `[render] scale`, `msaa`,
//! `bloom`, `ao`, `shadows`, `cascades`, `lights`), read by the same rule, so a game in a tier is the game its
//! file would be with those written there ([`Project::tiered`]).
//!
//! A game starts as its file is written, in no tier; a script asks for one by name
//! (`frame.tier`), which is how a settings menu and a save choose it.
//!
//! `adapt = ["medium", "low"]` in the table (the `adapt` feature: `frost export` gives it to a
//! game that writes the key) names the tiers a live player may step down through by itself,
//! best first, after the pixel budget's own steps (`frost_player`'s `budget.rs`). Off unless
//! written; a tier a script asks for ends it.

use std::borrow::Cow;

use frost_core::Display;

use super::{find, Item, Project, ProjectError, Reader};

/// One quality tier: what it writes otherwise than the project file does.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tier {
    pub(crate) name: String,
    /// `[window] fps` in this tier.
    fps: Option<u16>,
    /// `[render] scale` in this tier.
    scale: Option<f32>,
    /// `[render] msaa` in this tier.
    msaa: Option<u32>,
    /// `[render] shadows` in this tier.
    shadows: Option<bool>,
    /// `[render] cascades` in this tier.
    cascades: Option<u32>,
    /// `[render] lights` in this tier: a key of a program that draws 3D.
    #[cfg(feature = "3d")]
    lights: Option<u32>,
    /// Whether the file's `[render] bloom` and `ao` are drawn in this tier: a tier can
    /// leave one out, not add one the file has not.
    bloom: bool,
    ao: bool,
}

impl Reader<'_> {
    /// Reads the `[tiers]` table: its tiers in the order of their names.
    pub(super) fn tiers(&self, item: Item<'_, '_>) -> Result<Vec<Tier>, ProjectError> {
        let bad = |path: String, problem: String, item: Item<'_, '_>| ProjectError::BadValue {
            path,
            problem,
            line: self.line(item.span().start),
        };
        let mut tiers = Vec::new();
        for (name, item) in self.table("tiers", item)? {
            // The tiers a player adapts through (`adapt`), read once they are all known.
            #[cfg(feature = "adapt")]
            if name.get_ref() == "adapt" && item.get_ref().as_array().is_some() {
                continue;
            }
            let path = format!("tiers.{}", name.get_ref());
            let table = self.table(&path, item)?;
            self.only(table, &format!("{path}."), &super::keys::names(super::keys::TIER))?;
            if tiers.len() == frost_core::TIERS_MOST {
                let problem = format!("is one tier more than the {} a game names.", frost_core::TIERS_MOST);
                return Err(bad(path, problem, item));
            }
            let mut tier = Tier { name: name.get_ref().to_string(), ..Tier::default() };
            if let Some(item) = find(table, "fps") {
                let what = "the most pictures drawn a second (0: as many as the display shows)";
                let most = u64::from(frost_core::FPS_MOST);
                tier.fps = Some(self.whole(&format!("{path}.fps"), item, 0, most, what)? as u16);
            }
            if let Some(item) = find(table, "scale") {
                let asked = f64::from(self.number(&format!("{path}.scale"), item)?);
                let scale = Display::scale_of("it", asked)
                    .map_err(|said| bad(format!("{path}.scale"), format!("is {asked}, but {said}"), item))?;
                tier.scale = Some(scale);
            }
            if let Some(item) = find(table, "msaa") {
                let n = self.whole(&format!("{path}.msaa"), item, 1, 4, "sample count (1 or 4)")? as u32;
                if ![1, 4].contains(&n) {
                    return Err(bad(format!("{path}.msaa"), "must be 1 or 4.".to_owned(), item));
                }
                tier.msaa = Some(n);
            }
            if let Some(item) = find(table, "cascades") {
                let what = "the most cascades a sun's shadow map is split into (1 to 4)";
                tier.cascades = Some(self.whole(&format!("{path}.cascades"), item, 1, 4, what)? as u32);
            }
            #[cfg(feature = "3d")]
            if let Some(item) = find(table, "lights") {
                let most = frost_gfx::MOST_LIGHTS as u64;
                tier.lights =
                    Some(self.whole(&format!("{path}.lights"), item, 1, most, super::render::LIGHTS)? as u32);
            }
            let flag = |key: &str| {
                let read = |item: Item<'_, '_>| {
                    let flag = item.get_ref().as_bool();
                    flag.ok_or_else(|| self.wrong(&format!("{path}.{key}"), "true or false", item))
                };
                find(table, key).map(read).transpose()
            };
            tier.bloom = flag("bloom")?.unwrap_or(true);
            tier.ao = flag("ao")?.unwrap_or(true);
            tier.shadows = flag("shadows")?;
            tiers.push(tier);
        }
        Ok(tiers)
    }

    /// `[tiers] adapt`: the places of the tiers named, from 1 as [`Display::tier`] counts,
    /// in the order written (best first). Empty when the key is not written.
    #[cfg(feature = "adapt")]
    pub(super) fn adapt(&self, item: Item<'_, '_>, tiers: &[Tier]) -> Result<Vec<u8>, ProjectError> {
        let Some(item) =
            find(self.table("tiers", item)?, "adapt").filter(|item| item.get_ref().as_array().is_some())
        else {
            return Ok(Vec::new());
        };
        let bad = |problem: String| ProjectError::BadValue {
            path: "tiers.adapt".to_owned(),
            problem,
            line: self.line(item.span().start),
        };
        let names = self.strings("tiers.adapt", item)?;
        if names.is_empty() {
            return Err(bad("names no tier: write the tiers to step down through, best first, like [\"medium\", \"low\"], or leave the key out.".to_owned()));
        }
        let mut places = Vec::new();
        for name in &names {
            let Some(at) = tiers.iter().position(|tier| tier.name == *name) else {
                let known: Vec<&str> = tiers.iter().map(|tier| tier.name.as_str()).collect();
                return Err(bad(format!("names `{name}`, which is not a tier of this file (it has {known:?}): each is a `[tiers.NAME]` table.")));
            };
            let place = at as u8 + 1;
            if places.contains(&place) {
                return Err(bad(format!("names `{name}` twice: each tier is a step once.")));
            }
            places.push(place);
        }
        Ok(places)
    }
}

impl Project {
    /// The game's tiers as its scripts ask among them: each one's name and what the game
    /// asks of the display in it.
    pub(crate) fn tiers(&self) -> Vec<(String, Display)> {
        let asked = |(at, tier): (usize, &Tier)| Display {
            fps: tier.fps.unwrap_or(self.display.fps),
            scale: tier.scale.unwrap_or(self.display.scale),
            tier: at as u8 + 1,
        };
        self.tiers.iter().enumerate().map(|one| (one.1.name.clone(), asked(one))).collect()
    }

    /// What is drawn when a player adapts to tier `tier` while the game asks `asked` in no
    /// tier: the tier's own keys over what was asked (`frame.fps`, `frame.scale`).
    #[cfg(feature = "adapt")]
    pub(crate) fn over(&self, tier: u8, asked: Display) -> Display {
        match usize::from(tier).checked_sub(1).and_then(|at| self.tiers.get(at)) {
            Some(one) => {
                Display { fps: one.fps.unwrap_or(asked.fps), scale: one.scale.unwrap_or(asked.scale), tier }
            }
            None => asked,
        }
    }

    /// The project as its file would be with tier `tier`'s keys written in it; the
    /// project itself for 0 (no tier) and for a tier it has not.
    pub(crate) fn tiered(&self, tier: u8) -> Cow<'_, Project> {
        let Some(tier) = usize::from(tier).checked_sub(1).and_then(|at| self.tiers.get(at)) else {
            return Cow::Borrowed(self);
        };
        let mut project = self.clone();
        if !tier.bloom {
            project.bloom = None;
        }
        if !tier.ao {
            project.ao = None;
        }
        let raster = tier.msaa.is_some() || tier.shadows.is_some() || tier.cascades.is_some();
        #[cfg(feature = "3d")]
        let raster = raster || tier.lights.is_some();
        if raster {
            // A game with no `[render]` gains one of options alone: the engine's passes.
            let graph = project.render.get_or_insert_with(|| frost_gfx::graph::Graph {
                targets: Vec::new(),
                passes: Vec::new(),
                materials: Vec::new(),
                effects: Vec::new(),
                raster: frost_gfx::Raster::default(),
            });
            graph.raster.samples = tier.msaa.unwrap_or(graph.raster.samples);
            graph.raster.shadows = tier.shadows.unwrap_or(graph.raster.shadows);
            graph.raster.cascades = tier.cascades.unwrap_or(graph.raster.cascades);
            #[cfg(feature = "3d")]
            {
                graph.raster.lights = tier.lights.unwrap_or(graph.raster.lights);
            }
        }
        Cow::Owned(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str =
        "scene = \"s.toml\"\nspace = \"3d\"\n[window]\nfps = 60\n[render]\nmsaa = 4\nbloom = {}\nao = {}\n";

    #[test]
    fn a_tier_is_the_file_with_its_keys_written_there() {
        let tiers = "[tiers.low]\nfps = 30\nscale = 0.5\nmsaa = 1\nbloom = false\nao = false\nshadows = false\n[tiers.high]\n";
        let project = crate::project::parse(&format!("{GAME}{tiers}")).unwrap().unwrap();
        let high = Display { fps: 60, scale: 1.0, tier: 1 };
        let low = Display { fps: 30, scale: 0.5, tier: 2 };
        assert_eq!(project.tiers(), [("high".to_owned(), high), ("low".to_owned(), low)], "by name");
        // No tier, a tier that writes nothing, and a tier the file has not: the file itself.
        for same in [0, 1, 3] {
            assert_eq!(*project.tiered(same), project);
        }
        let drawn = project.tiered(2);
        let raster = drawn.render.as_ref().unwrap().raster;
        assert_eq!((raster.samples, raster.shadows, drawn.bloom, drawn.ao), (1, false, None, None));
        assert!(project.bloom.is_some() && project.ao.is_some(), "the file's own stay");
        // In a game with no `[render]`, a tier's options are the implicit graph's.
        let bare =
            crate::project::parse("scene = \"s.toml\"\n[tiers.low]\nshadows = false\n").unwrap().unwrap();
        let graph = bare.tiered(1).render.clone().unwrap();
        assert!(graph.passes.is_empty() && !graph.raster.shadows);
    }

    #[test]
    fn a_tier_caps_a_suns_cascades_as_render_cascades_does() {
        let project = crate::project::parse(&format!("{GAME}cascades = 3\n[tiers.phone]\ncascades = 1\n"))
            .unwrap()
            .unwrap();
        assert_eq!(project.render.as_ref().unwrap().raster.cascades, 3);
        assert_eq!(project.tiered(1).render.as_ref().unwrap().raster.cascades, 1);
        let bare = crate::project::parse("scene = \"s.toml\"\n").unwrap().unwrap();
        assert!(bare.render.is_none(), "as the light asks: no graph of options");
        for wrong in ["[render]\ncascades = 5", "[render]\ncascades = 0", "[tiers.low]\ncascades = 9"] {
            assert!(crate::project::parse(&format!("scene = \"s.toml\"\n{wrong}\n")).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_tier_caps_the_lights_as_render_lights_does() {
        let project = crate::project::parse(&format!(
            "{GAME}lights = 64\n[tiers.phone]\nlights = 24\n[tiers.tight]\nlights = 8\n"
        ))
        .unwrap()
        .unwrap();
        assert_eq!(project.render.as_ref().unwrap().raster.lights, 64);
        assert_eq!(project.tiered(1).render.as_ref().unwrap().raster.lights, 24);
        assert_eq!(project.tiered(2).render.as_ref().unwrap().raster.lights, 8);
        let bare = crate::project::parse("scene = \"s.toml\"\n").unwrap().unwrap();
        assert!(bare.render.is_none(), "as many as it holds: no graph of options");
        for wrong in ["[render]\nlights = 145", "[render]\nlights = 0", "[tiers.low]\nlights = 200"] {
            let said =
                crate::project::parse(&format!("scene = \"s.toml\"\n{wrong}\n")).unwrap_err().to_string();
            assert!(said.contains("point and spot lights"), "{wrong}: {said}");
        }
    }

    #[test]
    fn a_game_that_caps_its_lights_is_exported_with_3d_whose_player_alone_knows_the_key() {
        let three = |text: &str| crate::parts::three(&crate::project::parse(text).unwrap().unwrap());
        assert!(!three("scene = \"s.toml\"\n[render]\nshadows = false\n"), "a 2D game");
        assert!(three("scene = \"s.toml\"\n[render]\nlights = 8\n"), "[render] lights");
        assert!(three("scene = \"s.toml\"\n[tiers.phone]\nlights = 8\n"), "a tier's lights");
    }

    #[test]
    fn a_tier_is_held_to_the_rules_of_the_keys_it_writes() {
        let said = |tier: &str| match crate::project::parse(&format!("{GAME}[tiers.low]\n{tier}\n")) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("{tier} was read"),
        };
        assert!(said("fps = 241").contains("tiers.low.fps"), "{}", said("fps = 241"));
        assert!(said("scale = 0.25").contains("from 0.5"), "{}", said("scale = 0.25"));
        assert!(said("msaa = 2").contains("must be 1 or 4"), "{}", said("msaa = 2"));
        assert!(said("bloom = 1").contains("true or false"), "{}", said("bloom = 1"));
        assert!(said("pictures = 4").contains("tiers.low.pictures"), "{}", said("pictures = 4"));
        let many: String = (0..=frost_core::TIERS_MOST).map(|n| format!("[tiers.t{n}]\n")).collect();
        let error = crate::project::parse(&format!("{GAME}{many}")).unwrap_err().to_string();
        assert!(error.contains("one tier more than the 16"), "{error}");
    }
}
