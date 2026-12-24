//! `For`: whose a thing is. Every machine of an online game holds the whole world, the same
//! to the last bit: every player's camera, HUD and marks are in it, the checksum covers
//! them, and a script is never told which player sits at the machine it runs on. What
//! differs is what a program shows: the things with no `For`, and those `For` the player it
//! plays. So who is shown is asked where a picture is drawn or a sound is heard
//! ([`World::eyes`]), and nothing a step works out depends on it.
//!
//! `For = { player = 0 }` is shown to player 0 alone, `For = { except = 0 }` to everyone but
//! player 0 (the body its owner looks out of, the name over a head). What is under a thing
//! (`Parent`, and for a node of the interface the node it is in) is for whom that is, unless
//! it has a `For` of its own: one on a player's camera or on the root of their HUD is enough.

use crate::{ComponentId, Entity, PlayerId, Rows, Schema, Value, World, DEEPEST};

/// The component's name.
pub const FOR: &str = "For";

/// The `For` component: declared in every game.
pub fn for_schema() -> Schema {
    Schema::new(FOR).field("player", Value::I32(-1)).field("except", Value::I32(-1))
}

/// What one player is shown of a world ([`World::eyes`]).
#[derive(Clone, Copy, Debug)]
pub struct Eyes<'a> {
    world: &'a World,
    player: PlayerId,
    /// None in a world where nothing has a `For`: everything is shown, at the cost of a look.
    given: Option<Given<'a>>,
}

/// `For`'s rows, and the interface's `Node` with the names of the nodes they are in.
#[derive(Clone, Copy, Debug)]
struct Given<'a> {
    whose: ComponentId,
    player: Rows<'a, i32>,
    except: Rows<'a, i32>,
    node: Option<(ComponentId, &'a [String])>,
}

impl World {
    /// What `player` is shown of this world.
    pub fn eyes(&self, player: PlayerId) -> Eyes<'_> {
        let whose = self.component(FOR).filter(|whose| !self.is_empty(*whose));
        let given = whose.and_then(|whose| {
            let node = self.component(crate::parent::NODE);
            Some(Given {
                whose,
                player: self.column_i32(whose, "player")?,
                except: self.column_i32(whose, "except")?,
                node: node.and_then(|node| Some((node, self.column_str(node, "parent")?))),
            })
        });
        Eyes { world: self, player, given }
    }

    /// Gives `made` the `For` that says for whom `thing` is: a burst of specks is let go by
    /// its emitter and put under nothing.
    #[cfg(feature = "specks")]
    pub(crate) fn same_for(&mut self, thing: Entity, made: Entity) {
        let given = self.eyes(PlayerId(0)).given(thing);
        let Some((whose, (player, except))) = self.component(FOR).zip(given) else { return };
        // `made` is alive and the fields are the schema's: neither write is refused.
        let _ = self.insert(made, whose);
        let _ = self.set(made, whose, "player", Value::I32(player));
        let _ = self.set(made, whose, "except", Value::I32(except));
    }

    /// The cameras the world is looked at through, whoever plays: the lowest slot of those
    /// for everyone, then each player's own. One with no `Transform` is nowhere.
    pub(crate) fn cameras(&self) -> Vec<Entity> {
        let Some((camera, place)) = self.component("Camera").zip(self.component("Transform")) else {
            return Vec::new();
        };
        let eyes = self.eyes(PlayerId(0));
        let placed = self.entities(camera).filter(|eye| self.has(*eye, place));
        let mut cameras: Vec<_> = placed.map(|eye| (eyes.owner(eye), eye)).collect();
        cameras.sort_unstable();
        cameras.dedup_by_key(|(owner, _)| *owner);
        cameras.into_iter().map(|(_, eye)| eye).collect()
    }
}

impl<'a> Eyes<'a> {
    /// The world looked at.
    pub fn world(&self) -> &'a World {
        self.world
    }

    /// Who looks.
    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// The `player` and the `except` of `thing`, or of the nearest thing it is under that
    /// has a `For`; None for a thing that is for everyone.
    fn given(&self, thing: Entity) -> Option<(i32, i32)> {
        let given = self.given?;
        let mut at = thing;
        // No chain of parents is deeper, and one that comes back on itself ends here too.
        for _ in 0..=DEEPEST {
            if let Some(row) = self.world.row(at, given.whose) {
                return Some((given.player.at(row), given.except.at(row)));
            }
            let within = given.node.and_then(|(node, names)| Some(names[self.world.row(at, node)?].as_str()));
            at = match within.filter(|name| !name.is_empty()) {
                Some(name) => self.world.named(name)?,
                None => self.world.parent(at)?,
            };
        }
        None
    }

    /// Whether the player is shown `thing`.
    #[inline]
    pub fn see(&self, thing: Entity) -> bool {
        self.given.is_none() || self.shown(thing)
    }

    fn shown(&self, thing: Entity) -> bool {
        let me = i32::from(self.player.0);
        match self.given(thing) {
            Some((player, _)) if player >= 0 => player == me,
            Some((_, except)) => except != me,
            None => true,
        }
    }

    /// The one player `thing` is for; None for a thing more than one is shown.
    pub fn owner(&self, thing: Entity) -> Option<PlayerId> {
        self.given(thing).and_then(|(player, _)| u8::try_from(player).ok()).map(PlayerId)
    }

    /// Of the things with `component` that `fits` takes, the one that is the player's: the
    /// lowest slot of those `For` them, else of the others they are shown. What a picture
    /// has one of is chosen so: its camera, its sky, its fog, its wind, its view model.
    fn one_of(&self, component: ComponentId, fits: impl Fn(Entity) -> bool) -> Option<Entity> {
        let things = self.world.entities(component).filter(|thing| fits(*thing) && self.see(*thing));
        things.min_by_key(|thing| (self.owner(*thing).is_none(), thing.index()))
    }

    /// The thing with `component` that is the player's own, or else the lowest slot of
    /// those they are shown.
    pub fn one(&self, component: ComponentId) -> Option<Entity> {
        self.one_of(component, |_| true)
    }

    /// The camera the player looks through: their own, else the one that is for everyone.
    /// One with no `Transform` is nowhere, and is passed over.
    pub fn camera(&self) -> Option<Entity> {
        let (camera, place) = self.world.component("Camera").zip(self.world.component("Transform"))?;
        self.one_of(camera, |eye| self.world.has(eye, place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parent_schema, Space};

    fn world() -> World {
        let mut world = World::new();
        for schema in [
            Space::Three.transform(),
            Schema::new("Camera").field("fov", Value::F32(60.0)),
            Schema::new("Node").field("parent", Value::Str(String::new())),
            parent_schema(),
            for_schema(),
        ] {
            world.declare(schema).unwrap();
        }
        world
    }

    fn put(world: &mut World, name: &str, parts: &[(&str, &[(&str, Value)])]) -> Entity {
        let thing = world.spawn();
        world.name(thing, name).unwrap();
        for (part, fields) in parts {
            let part = world.component(part).unwrap();
            world.insert(thing, part).unwrap();
            for (field, value) in *fields {
                world.set(thing, part, field, value.clone()).unwrap();
            }
        }
        thing
    }

    fn seen(world: &World, thing: Entity) -> [bool; 3] {
        [0, 1, 2].map(|player| world.eyes(PlayerId(player)).see(thing))
    }

    const ALL: [bool; 3] = [true; 3];

    #[test]
    fn a_thing_is_shown_to_its_player_or_to_all_but_one_and_what_is_under_it_with_it() {
        let mut world = world();
        let of = |name: &str| Value::Str(name.into());
        let rock = put(&mut world, "rock", &[]);
        assert_eq!(seen(&world, rock), ALL, "nothing has a `For`");
        let mine = put(&mut world, "mine", &[("For", &[("player", Value::I32(1))])]);
        let body = put(&mut world, "body", &[("For", &[("except", Value::I32(0))])]);
        let both = put(&mut world, "both", &[("For", &[])]);
        assert_eq!(seen(&world, mine), [false, true, false]);
        assert_eq!(seen(&world, body), [false, true, true]);
        assert_eq!((seen(&world, both), seen(&world, rock)), (ALL, ALL), "a `For` that says nobody");
        // Under it by `Parent`, and by the node it is in, however deep; the nearest says.
        let hand = put(&mut world, "hand", &[("Parent", &[("of", of("mine"))])]);
        let ring = put(&mut world, "ring", &[("Parent", &[("of", of("hand"))])]);
        let mark = put(&mut world, "mark", &[("Parent", &[("of", of("hand"))]), ("For", &[])]);
        assert_eq!((seen(&world, hand), seen(&world, ring)), (seen(&world, mine), seen(&world, mine)));
        assert_eq!(seen(&world, mark), ALL, "its own `For` is for everyone");
        let root = ("For", &[("player", Value::I32(2))] as &[_]);
        put(&mut world, "hud", &[("Node", &[]), root]);
        put(&mut world, "row", &[("Node", &[("parent", of("hud"))])]);
        let heart = put(&mut world, "heart", &[("Node", &[("parent", of("row"))])]);
        assert_eq!(seen(&world, heart), [false, false, true]);
        let eyes = world.eyes(PlayerId(0));
        assert_eq!((eyes.owner(heart), eyes.owner(ring)), (Some(PlayerId(2)), Some(PlayerId(1))));
        assert_eq!((eyes.owner(body), eyes.owner(rock), eyes.owner(mark)), (None, None, None));
        // A chain that comes back on itself ends.
        let parent = world.component("Parent").unwrap();
        world.set(rock, parent, "of", Value::Str("rock".into())).unwrap_err();
        world.insert(rock, parent).unwrap();
        world.set(rock, parent, "of", Value::Str("rock".into())).unwrap();
        assert_eq!(seen(&world, rock), ALL);
    }

    #[test]
    fn a_player_looks_through_their_own_camera_and_else_through_the_one_for_everyone() {
        let mut world = world();
        let own = |player| [("Transform", &[] as &[_]), ("Camera", &[]), ("For", player)];
        assert_eq!(world.eyes(PlayerId(0)).camera(), None);
        // In the lowest slot, and nowhere: passed over.
        put(&mut world, "loose", &[("Camera", &[]), ("For", &[("player", Value::I32(1))])]);
        let shared = put(&mut world, "shared", &[("Transform", &[]), ("Camera", &[])]);
        put(&mut world, "later", &[("Transform", &[]), ("Camera", &[])]);
        let one = put(&mut world, "one", &own(&[("player", Value::I32(1))]));
        put(&mut world, "one more", &own(&[("player", Value::I32(1))]));
        let rest = put(&mut world, "rest", &own(&[("except", Value::I32(1))]));
        let camera = |world: &World, player| world.eyes(PlayerId(player)).camera();
        assert_eq!((camera(&world, 0), camera(&world, 1)), (Some(shared), Some(one)));
        world.despawn(shared);
        let later = world.named("later").unwrap();
        assert_eq!((camera(&world, 0), camera(&world, 1)), (Some(later), Some(one)));
        world.despawn(later);
        world.despawn(one);
        let more = world.named("one more");
        assert_eq!((camera(&world, 0), camera(&world, 1)), (Some(rest), more));
        assert_eq!(world.cameras(), [rest, more.unwrap()], "for the rest, then player 1's");
        // With none of their own and none for everyone, none.
        world.despawn(rest);
        assert_eq!((camera(&world, 0), camera(&world, 1)), (None, more));
    }

    /// `For` is in every game: with no row it moves no checksum.
    #[test]
    fn a_world_with_no_for_has_the_checksum_it_had_without_the_part() {
        let build = |with: bool| {
            let mut world = World::new();
            let transform = world.declare(Space::Two.transform()).unwrap();
            if with {
                world.declare(for_schema()).unwrap();
            }
            let node = world.declare(Schema::new("Mine").field("n", Value::I32(3))).unwrap();
            let thing = world.spawn();
            world.insert(thing, transform).unwrap();
            world.insert(thing, node).unwrap();
            world
        };
        assert_eq!(build(true).checksum(), build(false).checksum());
    }
}
