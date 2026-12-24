//! Which node has the focus: what is kept of it between steps, where it starts when
//! nothing has it, and where a direction takes it.

use frost_core::{Data, DataKey, Entity, PlayerId, Value, World};

use crate::layout::Placed;
use crate::widgets::Widget;
use crate::{text, whole, Ids};

/// The names the focus and the input of the step before are kept under in the world, one a
/// player (a project has at most sixteen). A moment kept under the old name of the first is
/// read under this one (`frost_core`'s `world/bytes.rs`).
#[rustfmt::skip]
const KEPT: [&str; 16] = [
    "frost_ui", "frost_ui.1", "frost_ui.2", "frost_ui.3", "frost_ui.4", "frost_ui.5", "frost_ui.6",
    "frost_ui.7", "frost_ui.8", "frost_ui.9", "frost_ui.10", "frost_ui.11", "frost_ui.12", "frost_ui.13",
    "frost_ui.14", "frost_ui.15",
];
/// How many numbers of the kept table come before what was remembered.
const FIXED: usize = 14;

/// Where in the numbers the world keeps under `name` a node is kept as its slot and its
/// generation (each the first of the two), for a table of `numbers`, when `name` is one a
/// player's focus is kept under: for a test of a change, which pairs two worlds' things by
/// name.
pub fn kept_things(name: &str, numbers: usize) -> Option<Vec<usize>> {
    let mut places = vec![0, 2];
    places.extend((FIXED..numbers).step_by(2));
    KEPT.contains(&name).then_some(places)
}

/// A node as it is kept: its slot and generation.
pub(crate) type Id = (u32, u32);

pub(crate) fn id(entity: Entity) -> Id {
    (entity.index(), entity.generation())
}

/// What is kept from one step to the next, in the world: numbers, so that it is hashed
/// and restored with everything else.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    /// The node with the focus, and the one the pointer pressed and has not let go of.
    pub(crate) focus: Option<Id>,
    pub(crate) grab: Option<Id>,
    pub(crate) dir: (i32, i32),
    pub(crate) accept: bool,
    pub(crate) back: bool,
    pub(crate) press: bool,
    /// Steps until a held direction counts again.
    pub(crate) wait: i32,
    pub(crate) pointer: (f32, f32),
    /// The pointer's press began on the interface, and is its own until it is let go.
    pub(crate) taken: bool,
    /// The focus was given since input was last read: what is held when it is read next
    /// was not pressed for the node that has it.
    pub(crate) unread: bool,
}

impl Kept {
    /// What the world keeps of `player`, with what was remembered put in `seen`: each a
    /// holder and the node in it that last had the focus, the most recent first.
    pub(crate) fn read(world: &World, player: PlayerId, seen: &mut Vec<(Id, Id)>) -> Option<Self> {
        seen.clear();
        let Some(Data::Table(table)) = world.state(KEPT[usize::from(player.0)]) else { return None };
        let at = |place: usize| match table.get(place) {
            Some((_, Data::Number(number))) => *number,
            _ => 0.0,
        };
        let pair = |place: usize| (at(place) as u32, at(place + 1) as u32);
        let entity = |place: usize| (at(place) >= 0.0).then(|| pair(place));
        seen.extend((FIXED..table.len()).step_by(4).map(|place| (pair(place), pair(place + 2))));
        Some(Self {
            focus: entity(0),
            grab: entity(2),
            dir: (at(4) as i32, at(5) as i32),
            accept: at(6) != 0.0,
            back: at(7) != 0.0,
            press: at(8) != 0.0,
            wait: at(9) as i32,
            pointer: (at(10) as f32, at(11) as f32),
            taken: at(12) != 0.0,
            unread: at(13) != 0.0,
        })
    }

    pub(crate) fn keep(&self, world: &mut World, player: PlayerId, seen: &[(Id, Id)]) {
        let entity = |entity: Option<Id>| match entity {
            Some((slot, generation)) => [f64::from(slot), f64::from(generation)],
            None => [-1.0, 0.0],
        };
        let (focus, grab) = (entity(self.focus), entity(self.grab));
        let fixed: [f64; FIXED] = [
            focus[0],
            focus[1],
            grab[0],
            grab[1],
            f64::from(self.dir.0),
            f64::from(self.dir.1),
            f64::from(u8::from(self.accept)),
            f64::from(u8::from(self.back)),
            f64::from(u8::from(self.press)),
            f64::from(self.wait),
            f64::from(self.pointer.0),
            f64::from(self.pointer.1),
            f64::from(u8::from(self.taken)),
            f64::from(u8::from(self.unread)),
        ];
        let seen = seen.iter().flat_map(|(holder, node)| [holder.0, holder.1, node.0, node.1].map(f64::from));
        let numbers = fixed.into_iter().chain(seen).enumerate();
        let table = numbers.map(|(at, number)| (DataKey::Number(at as f64), Data::Number(number)));
        world.set_state(KEPT[usize::from(player.0)], Data::Table(table.collect()));
    }
}

/// The node with `player`'s focus, as the world keeps it.
pub(crate) fn focused(world: &World, player: PlayerId) -> Option<Id> {
    Kept::read(world, player, &mut Vec::new()).and_then(|kept| kept.focus)
}

/// The node with player 0's focus, for the scripts (`ui.focused()`): the interface hands this
/// to them, so the core never names where the interface keeps its focus.
pub struct FocusRead;

impl frost_core::Focused for FocusRead {
    fn focused(&self, world: &World) -> Option<Entity> {
        let id = focused(world, PlayerId(0))?;
        let node = world.component("Node")?;
        world.entities(node).find(|entity| self::id(*entity) == id)
    }
}

/// The node a script or a client asked to have the focus, taken out of the world: it
/// is asked for once.
pub(crate) fn asked(world: &mut World) -> Option<Id> {
    let Some(Data::Table(table)) = world.state(frost_core::UI_FOCUS) else { return None };
    let number = |place: usize| match table.get(place) {
        Some((_, Data::Number(number))) => *number as u32,
        _ => 0,
    };
    let asked = (number(0), number(1));
    world.set_state(frost_core::UI_FOCUS, Data::Bool(false));
    Some(asked)
}

fn is_modal(ids: &Ids, world: &World, node: &Placed) -> bool {
    world.get(node.entity, ids.node, "modal") == Ok(Value::Bool(true))
}

/// The shown node that keeps the interface to itself: the modal one, and of several the
/// one with the highest `order`, then the last as the world keeps them. Of a player's own
/// nodes alone (`whose`): a menu one player opened does not take another's interface.
pub(crate) fn modal(ids: &Ids, world: &World, placed: &[Placed], whose: Whose) -> Option<usize> {
    let nodes = placed.iter().enumerate();
    let nodes = nodes.filter(|(at, node)| whose.uses(*at) && node.shown && is_modal(ids, world, node));
    nodes.max_by_key(|(at, node)| (whole(world, node.entity, ids.node, "order"), *at)).map(|(at, _)| at)
}

/// Who uses the interface in a pass, and which nodes are theirs: those `For` them, and of
/// player 0 also every node that is for more than one player.
#[derive(Clone, Copy)]
pub(crate) struct Whose<'a> {
    pub(crate) player: PlayerId,
    /// The player who uses each placed node; empty when that is player 0 for all.
    pub(crate) users: &'a [u8],
}

impl Whose<'_> {
    pub(crate) fn uses(&self, at: usize) -> bool {
        self.users.get(at).copied().unwrap_or(0) == self.player.0
    }
}

/// Whether the node at `at` is `top` or somewhere inside it.
pub(crate) fn within(placed: &[Placed], mut at: usize, top: usize) -> bool {
    loop {
        match placed[at].parent {
            _ if at == top => return true,
            Some(parent) => at = parent,
            None => return false,
        }
    }
}

/// Drops what was remembered of nodes that are gone, and of nodes in a modal node that
/// is hidden: a screen is come back to, a modal node opens as new. Says whether any went.
pub(crate) fn forget(ids: &Ids, world: &World, placed: &[Placed], seen: &mut Vec<(Id, Id)>) -> bool {
    let before = seen.len();
    seen.retain(|(holder, node)| {
        let find = |wanted: &Id| placed.iter().position(|node| id(node.entity) == *wanted);
        let (Some(_), Some(mut at)) = (find(holder), find(node)) else { return false };
        loop {
            if !placed[at].shown && is_modal(ids, world, &placed[at]) {
                return false;
            }
            match placed[at].parent {
                Some(parent) => at = parent,
                None => return true,
            }
        }
    });
    seen.len() != before
}

/// Remembers that the node at `at` has the focus, under what holds it: the nearest
/// node it is in that is modal or a grid, else the outermost. Says whether that is new.
pub(crate) fn remember(
    ids: &Ids,
    world: &World,
    placed: &[Placed],
    seen: &mut Vec<(Id, Id)>,
    at: usize,
) -> bool {
    let (mut holder, mut up) = (at, placed[at].parent);
    while let Some(parent) = up {
        holder = parent;
        if is_modal(ids, world, &placed[parent]) || world.has(placed[parent].entity, ids.grid) {
            break;
        }
        up = placed[parent].parent;
    }
    let entry = (id(placed[holder].entity), id(placed[at].entity));
    if seen.first() == Some(&entry) {
        return false;
    }
    seen.retain(|(holder, _)| *holder != entry.0);
    seen.insert(0, entry);
    true
}

/// Where the focus starts when nothing has it: the node that last had it among those
/// that can now, else the node the project names, else the highest (the leftmost of
/// those level).
pub(crate) fn begin(
    world: &World,
    placed: &[Placed],
    used: &[Widget],
    seen: &[(Id, Id)],
    start: &str,
) -> Option<usize> {
    let find = |wanted: Id| used.iter().position(|widget| widget.focus && id(widget.entity) == wanted);
    let level = |at: &usize| (-placed[used[*at].at].y, placed[used[*at].at].x);
    let reached = (0..used.len()).filter(|at| used[*at].focus);
    let highest =
        || reached.min_by(|a, b| level(a).partial_cmp(&level(b)).unwrap_or(std::cmp::Ordering::Equal));
    let remembered = seen.iter().find_map(|(_, node)| find(*node));
    remembered.or_else(|| world.named(start).and_then(|named| find(id(named)))).or_else(highest)
}

/// The node to go to from `from` in a direction, if there is one.
///
/// A node that names its neighbour that way goes there. A cell of a grid goes along its
/// row or its column, past cells that cannot be used, and stops at the edge unless a
/// node outside the grid lies that way. Any other goes to the nearest node ahead; one
/// that is a cell of another grid stands for the cell of that grid that last had the
/// focus. With none ahead, a node of a stack that runs that way goes round to the
/// stack's other end, and any other stays.
pub(crate) fn toward(
    ids: &Ids,
    world: &World,
    placed: &[Placed],
    used: &[Widget],
    seen: &[(Id, Id)],
    from: usize,
    dir: (i32, i32),
) -> Option<usize> {
    let here = &placed[used[from].at];
    let find = |wanted: Id| used.iter().position(|widget| widget.focus && id(widget.entity) == wanted);
    let field = match dir {
        (1, _) => "right",
        (-1, _) => "left",
        (_, 1) => "up",
        _ => "down",
    };
    let named = text(world, here.entity, ids.node, field);
    if let Some(next) = world.named(named).and_then(|named| find(id(named))) {
        return Some(next);
    }
    let grid = here.parent.filter(|parent| world.has(placed[*parent].entity, ids.grid));
    if let Some(grid) = grid {
        let cell_of = |at: usize| (placed[at].parent == Some(grid)).then_some(placed[at].cell);
        let cells = placed.iter().filter(|node| node.parent == Some(grid) && node.shown).count() as i32;
        let columns = whole(world, placed[grid].entity, ids.grid, "columns").max(1);
        let (mut row, mut column) = (here.cell / columns, here.cell % columns);
        loop {
            (row, column) = (row - dir.1, column + dir.0);
            let cell = row * columns + column;
            if row < 0 || column < 0 || column >= columns || cell >= cells {
                break;
            }
            let next = used.iter().position(|widget| widget.focus && cell_of(widget.at) == Some(cell));
            if next.is_some() {
                return next;
            }
        }
    }
    // Leaving a grid by its edge, only what is outside it is ahead. To what is outside
    // it a grid is one box: a button under the middle of a grid is below its corner
    // cells too, and is not beside any of them.
    let outside = |at: usize| grid.is_none() || placed[used[at].at].parent != grid;
    let wide = |at: usize| match placed[at].parent {
        Some(parent) if world.has(placed[parent].entity, ids.grid) => &placed[parent],
        _ => &placed[at],
    };
    if let Some(next) = ahead(placed, used, from, dir, outside, wide) {
        let there = placed[used[next].at].parent;
        let entered = there.filter(|parent| world.has(placed[*parent].entity, ids.grid));
        let left = entered.and_then(|grid| {
            let holder = id(placed[grid].entity);
            seen.iter().find(|(held, _)| *held == holder).and_then(|(_, node)| find(*node))
        });
        return left.or(Some(next));
    }
    if grid.is_some() {
        return None;
    }
    let stack = here.parent.filter(|parent| world.has(placed[*parent].entity, ids.stack))?;
    let down = matches!(text(world, placed[stack].entity, ids.stack, "dir"), "down" | "up");
    if down != (dir.1 != 0) {
        return None;
    }
    // The other end: the node of the stack furthest behind.
    let behind = |at: &usize| {
        let there = &placed[used[*at].at];
        (there.x - here.x) * dir.0 as f32 + (there.y - here.y) * dir.1 as f32
    };
    let others = (0..used.len()).filter(|at| *at != from && used[*at].focus);
    let others = others.filter(|at| placed[used[*at].at].parent == Some(stack));
    others.min_by(|a, b| behind(a).total_cmp(&behind(b))).filter(|at| behind(at) < 0.0)
}

/// The nearest node ahead of `from` among those `allowed`. `wide` gives the box that
/// says how far to the side a node is: its own, or the grid it is a cell of. A node
/// level with this one (the boxes overlap, seen along the direction) is nearer than any
/// that is not; one that is not counts when it is no further to the side than it is
/// ahead, and being off to the side counts double.
fn ahead<'a>(
    placed: &'a [Placed],
    used: &[Widget],
    from: usize,
    dir: (i32, i32),
    allowed: impl Fn(usize) -> bool,
    wide: impl Fn(usize) -> &'a Placed,
) -> Option<usize> {
    let (here, from_box) = (&placed[used[from].at], wide(used[from].at));
    let mut best: [Option<([f32; 3], usize)>; 2] = [None, None];
    for (at, widget) in used.iter().enumerate() {
        if at == from || !widget.focus || !allowed(at) {
            continue;
        }
        let (there, to_box) = (&placed[widget.at], wide(widget.at));
        let (along, own, across, reach) = match dir.0 != 0 {
            true => (
                (there.x - here.x) * dir.0 as f32,
                (there.y - here.y).abs(),
                (to_box.y - from_box.y).abs(),
                (from_box.h + to_box.h) / 2.0,
            ),
            false => (
                (there.y - here.y) * dir.1 as f32,
                (there.x - here.x).abs(),
                (to_box.x - from_box.x).abs(),
                (from_box.w + to_box.w) / 2.0,
            ),
        };
        if along <= 0.5 {
            continue;
        }
        let (which, score) = match across < reach {
            true => (0, [along, across, own]),
            false if across <= along => (1, [along + 2.0 * across, own, 0.0]),
            false => continue,
        };
        if best[which].is_none_or(|(least, _)| score < least) {
            best[which] = Some((score, at));
        }
    }
    best[0].or(best[1]).map(|(_, at)| at)
}
