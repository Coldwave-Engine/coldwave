//! What the interface's tests share: a bare world with no renderer and no scripts, only
//! the components the interface writes by name.
#![allow(dead_code)]

use frost_core::{ActionId, ComponentId, Entity, InputFrame, InputMap, PlayerId, Schema, Value, World};
use frost_ui::{Controls, Theme, Ui};

/// A world with the parts of the renderer's components the interface writes, an
/// interface over a frame of 320 by 180, and the actions it reads.
pub struct Bench {
    pub world: World,
    pub ui: Ui,
    pub input: InputFrame,
    pub actions: [ActionId; 7],
}

pub const X: usize = 0;
pub const Y: usize = 1;
pub const ACCEPT: usize = 2;
pub const BACK: usize = 3;
pub const PRESS: usize = 4;

/// How big a text is drawn, as a renderer would say: each letter 6 wide and each line
/// 10 high.
pub fn measure(world: &World, entity: Entity) -> Option<(f32, f32)> {
    let words = world.component("Text").filter(|words| world.has(entity, *words))?;
    let Ok(Value::Str(text)) = world.get(entity, words, "text") else { return None };
    let widest = text.split('\n').map(|line| line.chars().count()).max().unwrap_or(0);
    Some((widest as f32 * 6.0, text.split('\n').count() as f32 * 10.0))
}

pub fn bench(theme: Theme) -> Bench {
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    let sized = |name: &str, colour: &str| {
        Schema::new(name).field("w", Value::F32(1.0)).field("h", Value::F32(1.0)).color(colour, 0xffffff)
    };
    world.declare(sized("Rect", "color")).unwrap();
    world.declare(sized("Sprite", "tint")).unwrap();
    world
        .declare(
            Schema::new("Text")
                .field("text", Value::Str(String::new()))
                .color("color", 0xffffff)
                .field("align", Value::F32(0.5)),
        )
        .unwrap();
    world.declare(Schema::new("Opacity").field("alpha", Value::F32(1.0))).unwrap();
    world.declare(Schema::new("Screen")).unwrap();
    let one = |name: &str| Schema::new(name).field("x", Value::F32(1.0)).field("y", Value::F32(1.0));
    world.declare(one("Scale")).unwrap();
    let mut map = InputMap::default();
    let actions = ["x", "y", "accept", "back", "press", "px", "py"].map(|name| map.declare(name));
    let controls = Controls {
        x: Some(actions[X]),
        y: Some(actions[Y]),
        accept: Some(actions[ACCEPT]),
        back: Some(actions[BACK]),
        press: Some(actions[PRESS]),
        pointer: Some((PlayerId(0), actions[5], actions[6])),
    };
    let ui = Ui::new(&mut world, (320.0, 180.0), controls, theme).unwrap();
    let mut input = InputFrame::new(2, &map);
    // Player 0's pointer rests outside every node: the bottom left corner.
    input.set(PlayerId(0), actions[5], -1.0);
    input.set(PlayerId(0), actions[6], -1.0);
    Bench { world, ui, input, actions }
}

impl Bench {
    /// A named entity with the named components and the fields given as `Component.field`.
    pub fn make(&mut self, name: &str, components: &[&str], fields: &[(&str, Value)]) -> Entity {
        let entity = self.world.spawn();
        self.world.name(entity, name).unwrap();
        for component in ["Transform", "Screen"].iter().chain(components) {
            let id = self.id(component);
            self.world.insert(entity, id).unwrap();
        }
        for (path, value) in fields {
            self.set(entity, path, value.clone());
        }
        entity
    }

    pub fn id(&self, component: &str) -> ComponentId {
        self.world.component(component).unwrap_or_else(|| panic!("no component {component}"))
    }

    pub fn set(&mut self, entity: Entity, path: &str, value: Value) {
        let (component, field) = path.split_once('.').unwrap();
        self.world.set(entity, self.id(component), field, value).unwrap();
    }

    pub fn get(&self, entity: Entity, path: &str) -> Value {
        let (component, field) = path.split_once('.').unwrap();
        self.world.get(entity, self.id(component), field).unwrap()
    }

    pub fn number(&self, entity: Entity, path: &str) -> f32 {
        match self.get(entity, path) {
            Value::F32(number) => number,
            other => panic!("{path} is {other:?}"),
        }
    }

    pub fn at(&self, entity: Entity) -> (f32, f32) {
        (self.number(entity, "Transform.x"), self.number(entity, "Transform.y"))
    }

    /// How much of a node is shown once the nodes it is in have had their say: 0 when
    /// it is hidden.
    pub fn seen(&self, entity: Entity) -> f32 {
        match self.world.has(entity, self.id("Inherit")) {
            true => self.number(entity, "Inherit.alpha"),
            false => 1.0,
        }
    }

    pub fn hold(&mut self, action: usize, value: f32) {
        self.input.set(PlayerId(0), self.actions[action], value);
    }

    /// Puts the pointer at a place in frame units.
    pub fn point(&mut self, x: f32, y: f32) {
        self.input.set(PlayerId(0), self.actions[5], x / 320.0 * 2.0 - 1.0);
        self.input.set(PlayerId(0), self.actions[6], y / 180.0 * 2.0 - 1.0);
    }

    /// One step, and the events it sent: each one's name, the name of the entity it is
    /// about, and its value.
    pub fn step(&mut self) -> Vec<(String, String, Option<Value>)> {
        self.world.clear_events();
        self.ui.step(&mut self.world, &self.input, &mut measure).unwrap();
        let sent = self.world.new_events().iter().map(|event| {
            let about = event.entity.and_then(|entity| self.world.name_of(entity)).unwrap_or_default();
            (self.world.event_name(event.id).to_owned(), about.to_owned(), event.value.clone())
        });
        sent.collect()
    }

    /// The end of a step, when scripts have run: nodes are laid out and the focus given,
    /// and no input is read.
    pub fn settle(&mut self) {
        self.ui.settle(&mut self.world, &mut measure).unwrap();
    }

    /// The name of the node that has the focus.
    pub fn focus(&mut self) -> String {
        let tree = self.ui.tree(&self.world, PlayerId(0), &mut measure).unwrap();
        let focused = tree.iter().find(|branch| branch.focused);
        focused.and_then(|branch| self.world.name_of(branch.entity)).unwrap_or("nothing").to_owned()
    }

    /// A button of 60 by 20 that sends its own name, in `parent` (or in nothing).
    pub fn button(&mut self, name: &str, parent: &str, more: &[(&str, Value)]) -> Entity {
        let mut fields = vec![
            ("Node.parent", text(parent)),
            ("Node.w", Value::F32(60.0)),
            ("Node.h", Value::F32(20.0)),
            ("Button.event", text(name)),
        ];
        fields.extend_from_slice(more);
        self.make(name, &["Node", "Anchor", "Rect", "Button"], &fields)
    }

    /// The box of a node as the tree reports it: its left edge, its bottom, its width
    /// and its height.
    pub fn boxed(&mut self, name: &str) -> [f32; 4] {
        let tree = self.ui.tree(&self.world, PlayerId(0), &mut measure).unwrap();
        let node = self.world.named(name).unwrap();
        let branch = tree.iter().find(|branch| branch.entity == node).unwrap();
        let ((x, y), (w, h)) = (branch.at, branch.size);
        [x - w / 2.0, y - h / 2.0, w, h]
    }

    /// A press of an action for one step and its release in the next: what both sent.
    pub fn tap(&mut self, action: usize, value: f32) -> Vec<(String, String, Option<Value>)> {
        self.hold(action, value);
        let mut sent = self.step();
        self.hold(action, 0.0);
        sent.extend(self.step());
        sent
    }
}

pub fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

pub fn sent(name: &str, about: &str, value: Option<Value>) -> (String, String, Option<Value>) {
    (name.to_owned(), about.to_owned(), value)
}

/// A menu in the middle of the frame with three buttons stacked down it.
pub fn menu(bench: &mut Bench) -> [Entity; 4] {
    let menu = bench.make(
        "menu",
        &["Node", "Anchor", "Stack", "Opacity"],
        &[("Node.w", Value::F32(100.0)), ("Node.h", Value::F32(100.0)), ("Stack.gap", Value::F32(5.0))],
    );
    let button = |bench: &mut Bench, name: &str| {
        bench.make(
            name,
            &["Node", "Button", "Rect", "Opacity"],
            &[
                ("Node.parent", text("menu")),
                ("Node.w", Value::F32(80.0)),
                ("Node.h", Value::F32(30.0)),
                ("Button.event", text(name)),
            ],
        )
    };
    [menu, button(bench, "start"), button(bench, "options"), button(bench, "quit")]
}
