//! The exported game's host. Lending and keeping are the same as hosted C#; only the
//! synchronous call differs. In a browser the page instantiates one module in the
//! player's memory and the columns are lent where they are. On a desktop or a phone
//! (the `fusion-native` feature) the module is machine code in a library of the game's,
//! and its memory is the world's own, the columns where they are (`fusion_room.rs`).
#[cfg(not(feature = "fusion-native"))]
use crate::lent::Lent;
use crate::{
    csharp::calls::Calls,
    lent::{schema, written, Keeping, Lending, Written},
    ScriptError,
};
use frost_core::{Data, World};

#[cfg(not(feature = "fusion-native"))]
type Door = fn(&mut [usize; 13]);

struct Script {
    name: String,
    entry: usize,
    wants: Vec<String>,
    /// The parts the script's compiler listed, and `part.field` for each field of them the
    /// script may write; none when the description has no such line.
    writes: Option<Vec<String>>,
    /// The `uses` line: a part's name, then which of its columns (its fields in the
    /// world's order, then the three lists) the step takes; none in an older description.
    uses: Option<Vec<String>>,
    fields: Vec<String>,
    schema: String,
    components: Vec<Lending>,
    written: Written,
    /// For each part, which of its columns the step takes, in `uses`'s order; all of them
    /// when the description does not say.
    used: Written,
    keeping: Keeping,
    numbers: Vec<f64>,
    ready: bool,
    /// Whether the module has static fields (its description says `statics`).
    statics: bool,
    /// Whether the script itself has static fields, which the world keeps by value (its
    /// description says `saves`).
    saves: bool,
    /// Whether it has an `OnScene` (its description says `scene`).
    scene: bool,
    /// Whether it has an `OnRestore` (its description says `restore`).
    restore: bool,
    /// Where its counters of the engine's library are in the statics area (`counter`
    /// lines; `fusion/kept.rs`, `COUNTERS`), and where each one's number is in the run last
    /// handed out.
    counters: Vec<usize>,
    counted: Vec<usize>,
}

/// The profile's count of the steps whose static fields were handed over without a walk
/// (`FusionHost::hand_over`).
pub const QUIET: &str = "fusion.quiet";

/// The profile's counts of the times a statics area was made larger, and of the steps that
/// ran again once it was (`fusion_again.rs`).
pub const GREW: &str = "fusion.grew";
pub const AGAIN: &str = "fusion.again";

/// What the door runs of a script: its step; its `OnScene` as a scene starts, which is a
/// step of the script `3 * count + 2 + entry` lent no columns; or its `OnRestore` after the
/// game was put back, the script `4 * count + 2 + entry` (`fusion/emit/door.rs`).
#[derive(Clone, Copy)]
pub(crate) enum Way {
    Step(f32),
    Scene,
    Restore,
}

/// Fusion scripts loaded from the descriptions an export writes in place of the game's C#.
/// On a page the door is the page's (`web/fusion.js`); in a player on a desktop or a phone
/// it is the game's own library (`fusion_room.rs`). The door is synchronous: it retains
/// no address it is lent.
pub struct FusionHost {
    scripts: Vec<Script>,
    #[cfg(not(feature = "fusion-native"))]
    lent: Lent,
    #[cfg(not(feature = "fusion-native"))]
    door: Door,
    /// The step's arena, in the player's own memory, when a script's module takes from it:
    /// the module is told where it is in the loan's words 8 and 9, and writes it while a
    /// step runs, as it writes the columns it is lent. After it, in the same memory, the
    /// module's statics area when it has static fields: what they hold from step to step.
    #[cfg(not(feature = "fusion-native"))]
    arena: Option<Box<[u64]>>,
    /// How many bytes of that memory are the arena, how many the statics area, and how
    /// many the area's room after it (`fusion/emit/statics.rs`).
    #[cfg(not(feature = "fusion-native"))]
    lent_bytes: (usize, usize, usize),
    /// Whether the statics area has a persistent heap, which a step may fill; the world's
    /// columns a step may write, kept before each step of such a module (a page lends the
    /// world's own); and what a step stopped on a full heap asked the area to reach.
    #[cfg(not(feature = "fusion-native"))]
    heap: bool,
    /// The area's room, apart from it: a larger one is taken without moving the area.
    #[cfg(not(feature = "fusion-native"))]
    room: Option<Box<[u64]>>,
    #[cfg(not(feature = "fusion-native"))]
    columns: crate::fusion_again::Columns,
    #[cfg(not(feature = "fusion-native"))]
    asked: Option<u64>,
    /// Whether the module's classes have begun: the static fields have their first values.
    begun: bool,
    /// How many scripts the module holds: the door's steps after them are counted from it.
    count: usize,
    /// Whether the last attempt at a step found the script's kept numbers whole in the world.
    whole: bool,
    /// Where the module's run of a script's static fields is read into, kept from one
    /// hand-out to the next so that none takes memory anew.
    run: Vec<f64>,
    /// The statics area as it was before the step that is running, as far as it is used:
    /// a step that stops leaves the static fields as they were.
    #[cfg(not(feature = "fusion-native"))]
    before: Vec<u64>,
    #[cfg(feature = "fusion-native")]
    room: crate::fusion_room::Room,
}

/// Whether two runs of numbers read the same, as `Data`'s compare has it: as long, and every
/// number the same `frost_core::bits`. A run of static fields is tens of thousands of numbers,
/// compared after every step; so a block is compared by its plain bits with no stop inside
/// it, which the compiler makes vector compares, and only a block that differs there is read
/// number by number (two not-a-numbers of other payloads are still the same).
fn same_numbers(a: &[f64], b: &[f64]) -> bool {
    let bits = frost_core::bits;
    a.len() == b.len()
        && a.chunks(64).zip(b.chunks(64)).all(|(a, b)| {
            a.iter().zip(b).fold(true, |same, (a, b)| same & (a.to_bits() == b.to_bits()))
                || a.iter().zip(b).all(|(a, b)| bits(*a) == bits(*b))
        })
}

/// Which of `part`'s columns a `uses` line names: its `fields` and then its three lists.
fn used(uses: &[String], part: &str, fields: usize) -> Vec<bool> {
    let mut used = vec![false; fields + 3];
    let mut mine = false;
    for word in uses {
        match word.parse::<usize>() {
            Ok(at) if mine => {
                if let Some(column) = used.get_mut(at) {
                    *column = true;
                }
            }
            Ok(_) => {}
            Err(_) => mine = word == part,
        }
    }
    used
}

fn error(name: &str, message: &str) -> ScriptError {
    ScriptError::Runtime {
        script: name.to_owned(),
        line: None,
        message: message.to_owned(),
        entity: None,
        fault: None,
        library: None,
    }
}

/// What a step that did not finish stopped with: the script's own line for a stop of its
/// own, and what happened for calls nested too deep (the module counts them on every
/// route, `fusion/emit/depth.rs`) and for the one the native door tells apart.
fn stopped(name: &str, result: i32) -> ScriptError {
    #[cfg(feature = "fusion-native")]
    if result == crate::fusion_room::OUT {
        return error(name, "Fusion stopped: the compiled step reached outside the memory it was lent, which the game's own code cannot do; export the game again");
    }
    if result < 0 && result.unsigned_abs() & crate::fusion::DEEP != 0 {
        return error(name, &format!("Fusion stopped: its calls nested deeper than {}, the most a compiled step may; a method that calls itself needs an end it reaches sooner", crate::fusion::DEEPEST));
    }
    // A stop that says something (a `throw` with a message) has a mark of its own on its
    // line; a native player reads the words out of the memory it lent ([`said`]).
    let (full, lasting, long) =
        (crate::fusion::ARENA_FULL, crate::fusion::LASTING_FULL, crate::fusion::ENGINE_FULL);
    let said = crate::fusion::SAID;
    let mut stopped = if result < 0 && result.unsigned_abs() & long != 0 {
        error(name, &format!("Fusion stopped: this line hands the engine more than {} characters of text in one call, the most a call of a step Fusion compiled takes (.NET takes any; say less in one call)", crate::fusion::tree::ENGINE_UNITS))
    } else if result < 0 && result.unsigned_abs() & lasting != 0 {
        error(name, &crate::fusion_again::most_words())
    } else if result < 0 && result.unsigned_abs() & full != 0 {
        error(name, &format!("Fusion stopped: the step's arena of {} MiB is full; what a step makes with `new`, `stackalloc` and a `List` comes from it and is let go of when the step ends, and this line asked for more", crate::fusion::ARENA_SIZE >> 20))
    } else {
        error(name, "Fusion stopped at an invalid column index, an index outside an array, a span or a list, a null object, a list changed while a `foreach` went over it, or an arithmetic operation; check this line")
    };
    if let ScriptError::Runtime { line, .. } = &mut stopped {
        let refused = crate::fusion::ENGINE_REFUSED;
        *line = (result < 0)
            .then(|| (result.unsigned_abs() & !(full | lasting | long | said | refused)) as usize);
    }
    stopped
}

/// Whether a stop is the engine's refusal that nothing caught, with nothing said of its
/// own (a script may throw an `EngineError` with its words).
fn refusal(result: i32) -> bool {
    let mark = result.unsigned_abs();
    result < 0 && mark & crate::fusion::ENGINE_REFUSED != 0 && mark & crate::fusion::SAID == 0
}

/// Whether a stop says something: its words are then the error's, as the .NET host's are
/// (the exception's class, a colon and its message).
#[cfg(feature = "fusion-native")]
fn says(result: i32) -> bool {
    !matches!(result, -0x7FFF_0002..=-0x7FFF_0001)
        && result < 0
        && result.unsigned_abs() & crate::fusion::SAID != 0
}

impl FusionHost {
    /// A host whose door runs in the page, with the loan exclusively borrowed for the
    /// call. Its six loan words match the emitter; word 6 is the operation (0 count,
    /// 1 fresh, 2 step), and word 7 the answer (0 success, or a negative source line).
    #[cfg(not(feature = "fusion-native"))]
    pub fn new(door: Door) -> Self {
        Self {
            scripts: Vec::new(),
            lent: Lent::default(),
            door,
            arena: None,
            lent_bytes: (0, 0, 0),
            heap: false,
            room: None,
            columns: crate::fusion_again::Columns::default(),
            asked: None,
            begun: false,
            count: 0,
            whole: false,
            run: Vec::new(),
            before: Vec::new(),
        }
    }

    /// A host whose door is the game's own library, compiled by `frost export` from the
    /// same module (`csharp/fusion.dylib` beside the game, or the app's own on a phone).
    /// It is opened at the first call, so a game with no Fusion script needs none.
    #[cfg(feature = "fusion-native")]
    pub fn native() -> Self {
        Self {
            scripts: Vec::new(),
            room: crate::fusion_room::Room::default(),
            begun: false,
            count: 0,
            whole: false,
            run: Vec::new(),
        }
    }

    /// Says where the game's own files are: its library is looked for from there.
    #[cfg(feature = "fusion-native")]
    pub fn at(&mut self, folder: &std::path::Path) {
        self.room.at(folder);
    }

    /// How many scripts the module holds: none when there is no module.
    #[cfg(not(feature = "fusion-native"))]
    fn count(&mut self) -> Result<usize, String> {
        let mut count = [0; 13];
        count[7] = usize::MAX;
        (self.door)(&mut count);
        Ok(if count[7] == usize::MAX { 0 } else { count[7] })
    }

    #[cfg(feature = "fusion-native")]
    fn count(&mut self) -> Result<usize, String> {
        self.room.count()
    }

    /// The scripts loaded, by name: each runs as Fusion compiled it.
    pub fn names(&self) -> Vec<&str> {
        self.scripts.iter().map(|script| script.name.as_str()).collect()
    }

    /// Loads an export's description, refusing source code with the web-route advice.
    pub fn load(&mut self, name: &str, text: &str) -> Result<(), ScriptError> {
        let refused = || {
            let how = if cfg!(feature = "fusion-native") { "`frost export`" } else { "`frost export web`" };
            error(name, &format!("this player needs a Fusion description: mark every C# Step class [FusionCompile] and export again with {how}"))
        };
        if self.scripts.iter().any(|s| s.name == name) {
            return Err(ScriptError::AlreadyLoaded { script: name.to_owned() });
        }
        let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key));
        let entry = value("compiled ").and_then(|v| v.parse::<usize>().ok()).ok_or_else(refused)?;
        let wants = value("wants ").ok_or_else(refused)?.split_whitespace().map(str::to_owned).collect();
        let writes = value("writes ").map(|words| words.split_whitespace().map(str::to_owned).collect());
        let uses = value("uses ").map(|words| words.split_whitespace().map(str::to_owned).collect());
        let fields: Vec<String> =
            value("keeps ").ok_or_else(refused)?.split_whitespace().map(str::to_owned).collect();
        if fields.iter().any(|f| {
            !f.split_once(':').is_some_and(|(_, k)| {
                let number = |k: &str| matches!(k, "bool" | "i32" | "u32" | "f32" | "f64");
                number(k) || k == "thing" || k.strip_prefix("list_").is_some_and(number)
            })
        }) {
            return Err(refused());
        }
        let schema =
            text.lines().filter_map(|l| l.strip_prefix("schema ")).map(|l| format!("{l}\n")).collect();
        // How many bytes the module's statics area is, when it has static fields.
        let statics = value("statics ").and_then(|bytes| bytes.trim().parse::<usize>().ok()).unwrap_or(0);
        // The module takes from the step's arena: the step is lent above it, and above the
        // statics area after it.
        #[cfg(feature = "fusion-native")]
        {
            if value("arena ").is_some() {
                self.room.arena();
            }
            self.room.statics(statics);
        }
        // On a page, both are taken from the player's own memory, once, and the area's room
        // after them.
        #[cfg(not(feature = "fusion-native"))]
        {
            let arena = if value("arena ").is_some() { crate::fusion::ARENA_SIZE as usize } else { 0 };
            let (area, heap) = crate::fusion_again::first_area(statics);
            self.heap |= heap;
            let area = area.max(self.lent_bytes.1);
            let wanted = (arena.max(self.lent_bytes.0), area, (2 * area).max(self.lent_bytes.2));
            if wanted != self.lent_bytes {
                self.lent(wanted);
            }
        }
        self.scripts.push(Script {
            name: name.to_owned(),
            entry,
            wants,
            writes,
            uses,
            fields,
            schema,
            components: Vec::new(),
            written: Written::new(),
            used: Written::new(),
            keeping: Keeping::new(name, &[], &[]),
            numbers: Vec::new(),
            ready: false,
            statics: statics > 0,
            saves: text.lines().any(|line| line == "saves"),
            scene: text.lines().any(|line| line == "scene"),
            restore: text.lines().any(|line| line == "restore"),
            counters: text.lines().filter_map(|line| line.strip_prefix("counter ")?.parse().ok()).collect(),
            counted: Vec::new(),
        });
        Ok(())
    }

    /// Begins the module's classes, once: every static field is given its first value and
    /// every static constructor runs, in the trees' order, before any step (a step of the
    /// script after the last is that alone, and answers 1: `fusion/emit/statics.rs`).
    fn begin(&mut self, count: usize) -> Result<(), ScriptError> {
        if self.begun || !self.scripts.iter().any(|script| script.statics) {
            return Ok(());
        }
        let name = self.scripts[0].name.clone();
        #[cfg(not(feature = "fusion-native"))]
        let answer = {
            let [start, end, room, room_end] = self.lent_at();
            let mut loan = [count, 0, 0, 0, 0, 0, 2, usize::MAX, start, end, 0, room, room_end];
            (self.door)(&mut loan);
            loan[7] as i32
        };
        #[cfg(feature = "fusion-native")]
        let answer = self.room.begin(count).map_err(|message| error(&name, &message))?;
        if answer != 1 {
            let mut stopped = stopped(&name, answer);
            if let ScriptError::Runtime { message, .. } = &mut stopped {
                #[cfg(feature = "fusion-native")]
                if let Some(words) = self.room.said().filter(|_| says(answer)) {
                    *message = words;
                }
                *message = format!("as the script's classes began, before the first step: {message}");
            }
            return Err(stopped);
        }
        self.begun = true;
        Ok(())
    }

    /// Validates descriptions against the actual world and initializes kept state.
    pub fn settle(&mut self, world: &mut World) -> Result<(), ScriptError> {
        if self.scripts.iter().all(|s| s.ready) {
            return Ok(());
        }
        let count = self.count().map_err(|message| error(&self.scripts[0].name, &message))?;
        self.count = count;
        if self.scripts.iter().all(|script| script.entry < count) {
            self.begin(count)?;
        }
        for at in 0..self.scripts.len() {
            if self.scripts[at].ready {
                continue;
            }
            // What its static fields hold before any step, for the world to keep.
            let handed = match self.scripts[at].saves && self.scripts[at].entry < count {
                true => Some(self.handed_out(at)?),
                false => None,
            };
            let script = &mut self.scripts[at];
            if script.entry >= count {
                return Err(error(
                    &script.name,
                    "the Fusion module is missing or has no such script; export the game again",
                ));
            }
            if script.schema != schema(world) {
                return Err(error(
                    &script.name,
                    "the Fusion module was compiled for other components or fields; export the game again",
                ));
            }
            for name in &script.wants {
                let component = world.component(name).ok_or_else(|| {
                    error(&script.name, &format!("the game has no component `{name}`; export again"))
                })?;
                let fields: Vec<_> = world
                    .schema(component)
                    .fields()
                    .iter()
                    .map(|f| (f.name.clone(), f.default.field_type()))
                    .collect();
                // The fields of this part the script may write: `part.field` words, when
                // the part itself is listed.
                let listed = script.writes.as_ref().filter(|writes| writes.contains(name));
                script.written.push(listed.and_then(|writes| {
                    let own =
                        writes.iter().filter_map(|word| word.strip_prefix(name.as_str())?.strip_prefix('.'));
                    written(&fields, &own.collect::<Vec<_>>())
                }));
                script.used.push(script.uses.as_ref().map(|uses| used(uses, name, fields.len())));
                script.components.push((component, fields));
            }
            script.numbers.resize(script.fields.len(), 0.0);
            #[cfg(not(feature = "fusion-native"))]
            let fresh = {
                let mut fresh = [
                    script.entry,
                    0,
                    0,
                    script.numbers.as_mut_ptr() as usize,
                    0,
                    0,
                    1,
                    usize::MAX,
                    0,
                    0,
                    0,
                    0,
                    0,
                ];
                (self.door)(&mut fresh);
                fresh[7] as i32
            };
            #[cfg(feature = "fusion-native")]
            let fresh = self
                .room
                .fresh(script.entry, &mut script.numbers)
                .map_err(|message| error(&script.name, &message))?;
            if fresh != 0 {
                return Err(error(&script.name, "Fusion could not initialize state; export again"));
            }
            script.keeping = Keeping::new(&script.name, &script.fields, &script.numbers);
            // A world that keeps the script's static fields already (one put back, or a
            // game going on under new code) has them put back before the first step.
            let held = script.keeping.statics_wanted(world).is_some();
            script.keeping.statics_are(handed);
            if !script.keeping.is_empty() || (script.saves && !held) {
                script.keeping.read(world, &mut script.numbers);
                if !held {
                    script.keeping.store(world, &script.numbers, &[]);
                }
            }
            script.ready = true;
        }
        Ok(())
    }

    /// Runs every loaded script, in the order loaded, with nothing to answer what one
    /// asks of the engine but the world: what a game with only Fusion's scripts and no
    /// host of C# around them is stepped with (a test's). A game's own are stepped by
    /// the C# host, in the project's order (`FusionHost::step_one`).
    pub fn step(&mut self, world: &mut World, seconds: f32) -> Result<(), ScriptError> {
        self.settle(world)?;
        let mut calls = Calls { seconds, ..Calls::default() };
        for at in 0..self.scripts.len() {
            self.run(at, world, &mut calls, Way::Step(seconds), 0)?;
        }
        Ok(())
    }

    /// One step of the script at `at`, or its `OnScene` or `OnRestore` (nothing, for a script
    /// with none).
    /// State is read from the world every time, so restores and scene changes carry no
    /// hidden state. What the script asks of the engine `calls` answers, and what it asked
    /// to change is done when it returns, whether it finished or stopped, as after a script
    /// .NET runs (`csharp::done`); a write is told with `version`, the script's place among
    /// the C# host's codes.
    pub(crate) fn run(
        &mut self,
        at: usize,
        world: &mut World,
        calls: &mut Calls,
        way: Way,
        version: u32,
    ) -> Result<(), ScriptError> {
        self.settle(world)?;
        match way {
            Way::Scene if !self.scripts[at].scene => return Ok(()),
            Way::Restore if !self.scripts[at].restore => return Ok(()),
            _ => {}
        }
        // `OnRestore` runs before what the world keeps of the static fields is put back (at
        // the next step), and hands nothing out: what it writes of those is undone, and of the
        // module's own kept, as under .NET.
        let restoring = matches!(way, Way::Restore);
        if !restoring {
            self.statics_back(world)?;
        }
        let count = self.count;
        // A step of a module whose persistent heap a step may fill runs again, once the
        // heap is large enough, when it stopped for want of room (`fusion_again.rs`): what
        // the calls gathered is as it began, and what the step prints is held until it is over.
        let again = self.heap();
        let began = again.then(|| crate::fusion_again::Began::of(calls));
        let printing = again.then(crate::fusion_again::Printing::hold);
        let result = loop {
            let result = self.attempt(at, world, calls, way, count);
            let Some(asked) = self.asked(world, at) else { break result };
            if let (Some(began), Some(printing)) = (&began, &printing) {
                began.again(calls);
                printing.again();
            }
            let bytes = crate::fusion_again::larger(self.area(), asked)
                .map_err(|message| error(&self.scripts[at].name, &message))?;
            self.grow(bytes)?;
            frost_profile::count(GREW, 1);
            frost_profile::count(AGAIN, 1);
        };
        crate::fusion_again::Began::over(calls);
        drop(printing);
        let script = &mut self.scripts[at];
        // What it asked of the world before it stopped, if it stopped, is done all the same.
        let refused = std::mem::take(&mut calls.failure);
        let made = crate::csharp::done(world, calls, &script.name, version);
        let result = result.map_err(|message| error(&script.name, &message))?;
        if result != 0 {
            let mut stopped = stopped(&script.name, result);
            // The engine's refusal stopped it: the engine's sentence says why, and a change
            // refused when a read handed it over names its own line, as under .NET.
            if let (ScriptError::Runtime { message, line, .. }, true) = (&mut stopped, refusal(result)) {
                *message = refused;
                if let Some(at) = calls.pending.refused {
                    *line = Some(at as usize);
                }
            }
            // What a `throw` said, in the .NET host's words for it.
            #[cfg(feature = "fusion-native")]
            if let (ScriptError::Runtime { message, .. }, Some(words)) =
                (&mut stopped, self.room.said().filter(|_| says(result)))
            {
                *message = words;
            }
            return Err(stopped);
        }
        let whole = self.whole;
        let script = &mut self.scripts[at];
        script.keeping.arrived(&mut script.numbers, &made?);
        if !script.keeping.is_empty() && (!whole || script.keeping.changed(&script.numbers, &calls.kept)) {
            script.keeping.store(world, &script.numbers, &calls.kept);
        }
        // What its static fields hold now, by value, kept with the world.
        if self.scripts[at].saves && !restoring {
            let _span = frost_profile::span("fusion.saves");
            self.hand_over(at, world, &calls.kept)?;
        }
        // A collection that left more than half of the heap in use: the area is made twice
        // as large before the next step.
        if again && self.wants_more() {
            let bytes = crate::fusion_again::larger(self.area(), 0)
                .map_err(|message| error(&self.scripts[at].name, &message))?;
            self.grow(bytes)?;
            frost_profile::count(GREW, 1);
        }
        Ok(())
    }

    /// One attempt at a step of the script at `at`: its numbers read from the world, its
    /// lists lent, the random source the world's, and the door called. The door's answer.
    fn attempt(
        &mut self,
        at: usize,
        world: &mut World,
        calls: &mut Calls,
        way: Way,
        count: usize,
    ) -> Result<i32, String> {
        // Only a module whose static fields are kept can be put back in a larger area.
        #[cfg(not(feature = "fusion-native"))]
        let grows = self.scripts.iter().any(|script| script.saves);
        let script = &mut self.scripts[at];
        // An `OnScene` and an `OnRestore` are lent no columns, and have no dt.
        let none = Written::new();
        let (number, given, seconds) = match way {
            Way::Step(seconds) => {
                (script.entry, (&script.components[..], &script.written, &script.used), seconds)
            }
            Way::Scene => (3 * count + 2 + script.entry, (&[][..], &none, &none), 0.0),
            Way::Restore => (4 * count + 2 + script.entry, (&[][..], &none, &none), 0.0),
        };
        let _span = frost_profile::span("fusion");
        self.whole = script.keeping.read(world, &mut script.numbers);
        // The lists it keeps, for its ways in to ask for and hand back (`fusion/lists.rs`).
        script.keeping.lend(&mut calls.kept);
        calls.rng = Some(world.rng().clone());
        (calls.order, calls.coming) = (0, 0);
        calls.failure.clear();
        calls.begin_pending();
        #[cfg(not(feature = "fusion-native"))]
        let result: Result<i32, String> = {
            // The columns it may write, as the world has them: it writes the world's own.
            if self.heap {
                self.columns.keep(world, given);
            }
            self.lent.fill(world, given.0);
            let [start, end, room, room_end] =
                routes::lent_at(&mut self.arena, &mut self.room, self.lent_bytes);
            let arena = self.lent_bytes.0;
            // The static fields as they are now, and the persistent heap up to its next
            // free address (the area's second word, when it has a heap).
            let (first, words) = (arena / 8, self.lent_bytes.1 / 8);
            let used = self.arena.as_ref().filter(|_| words > 0).map_or(0, |all| {
                let next = (all[first] >> 32) as usize;
                if next > end && next <= end + words * 8 {
                    (next - end).div_ceil(8)
                } else {
                    words
                }
            });
            self.before.clear();
            if let Some(all) = &self.arena {
                self.before.extend_from_slice(&all[first..first + used]);
            }
            let mut loan = [
                number,
                self.lent.columns() as usize,
                self.lent.counts() as usize,
                script.numbers.as_mut_ptr() as usize,
                seconds.to_bits() as usize,
                self.lent.slots() as usize,
                2,
                usize::MAX,
                start,
                end,
                // The ring the step writes its sets down in (`csharp/calls/pending.rs`).
                calls.ring_here(world),
                room,
                room_end,
            ];
            let door = self.door;
            // What the module asks of the engine comes back through the page to the
            // player's `frost_cs_call`, which a player with `csweb` has: it answers for
            // the step said to be running (`dotnet.rs`). Any other player's page refuses.
            #[cfg(feature = "csweb")]
            crate::dotnet::fused(world, calls, &self.lent, || door(&mut loan));
            #[cfg(not(feature = "csweb"))]
            door(&mut loan);
            // A stop on a full heap the area can be made large enough for: nothing it wrote
            // down is handed over, for it runs again.
            let answer = loan[7] as i32;
            if self.heap && answer < 0 && answer.unsigned_abs() & crate::fusion::LASTING_FULL != 0 {
                let next = self.arena.as_ref().map_or(0, |all| (all[first] >> 32) as usize);
                let asked = if next > end + words * 8 { (next - end) as u64 } else { u64::MAX };
                if grows && crate::fusion_again::larger(words * 8, asked).is_ok() {
                    self.asked = Some(asked);
                }
            }
            if self.asked.is_none() {
                self.columns.forget();
            }
            // What it wrote down is handed over before the step is over.
            let result = match self.asked {
                Some(_) => answer,
                None => calls.end_pending_here(world, answer),
            };
            self.lent.give_back(world, given.0, given.1);
            // A step that stopped leaves the static fields as they were.
            if let (true, Some(all)) = (result != 0, self.arena.as_mut()) {
                all[first..first + used].copy_from_slice(&self.before);
            }
            Ok(result)
        };
        #[cfg(feature = "fusion-native")]
        let result = self.room.step(world, number, given, (&mut script.numbers, calls), seconds);
        result
    }

    /// Keeps in the world what the static fields of the script at `at` hold after a step.
    /// A step that left the statics area and the persistent heap as they were, byte for
    /// byte, but for the library's counters, is not walked: the last run is kept, with the
    /// counters' numbers written in (the run is a function of those bytes, so this is the run
    /// the walk gives). The checking mode walks it all the same and stops on any difference.
    fn hand_over(&mut self, at: usize, world: &mut World, lists: &[Vec<f64>]) -> Result<(), ScriptError> {
        let script = &self.scripts[at];
        let quiet = self.quiet(&script.counters).and_then(|values| {
            let Some(Data::Numbers(last)) = script.keeping.statics_kept(world) else { return None };
            let places = (script.counted.len() == values.len()).then_some(&script.counted)?;
            if places.iter().zip(&values).all(|(at, value)| last.get(*at) == Some(&f64::from(*value))) {
                return Some(None);
            }
            let mut run = last.to_vec();
            for (at, value) in places.iter().zip(&values) {
                *run.get_mut(*at)? = f64::from(*value);
            }
            Some(Some(Data::Numbers(run.into())))
        });
        let check = crate::lent::checking_kept();
        if quiet.is_some() {
            frost_profile::count(QUIET, 1);
        }
        if let (Some(quiet), false) = (&quiet, check) {
            if let Some(held) = quiet.clone() {
                let script = &mut self.scripts[at];
                script.keeping.statics_changed(world, &script.numbers, lists, held);
            }
            return Ok(());
        }
        let held = self.handed_out(at)?;
        let script = &mut self.scripts[at];
        if let Some(quiet) = quiet {
            let kept = quiet.as_ref().or(script.keeping.statics_kept(world));
            if kept != Some(&held) {
                return Err(error(&script.name, "FROST_FUSION_CHECK_KEPT: the static fields' hand-over that was not walked is not what the walk gives; this is a fault of the engine's"));
            }
        }
        // `handed_out` gives the run last handed out itself when this one reads the same:
        // any other was compared with it there, and differs.
        match (script.keeping.handed(), &held) {
            (Some(Data::Numbers(last)), Data::Numbers(now)) if !std::sync::Arc::ptr_eq(last, now) => {
                script.keeping.statics_changed(world, &script.numbers, lists, held);
            }
            _ => script.keeping.keep_statics(world, &script.numbers, lists, held),
        }
        Ok(())
    }

    /// What [`Room::quiet`] says of the step that just ended; a page walks every step.
    #[cfg(feature = "fusion-native")]
    fn quiet(&self, counters: &[usize]) -> Option<Vec<i32>> {
        self.room.quiet(counters)
    }

    #[cfg(not(feature = "fusion-native"))]
    fn quiet(&self, _: &[usize]) -> Option<Vec<i32>> {
        None
    }

    /// What the static fields of the script at `at` hold, as the world keeps it: the
    /// numbers, which are the one text of them wherever the world is read (`Data::Numbers`).
    /// A run that reads as the last one handed out is that one, shared, not a new copy.
    fn handed_out(&mut self, at: usize) -> Result<Data, ScriptError> {
        let (entry, mut run) = (self.scripts[at].entry, std::mem::take(&mut self.run));
        let saved = self.save(entry, &mut run);
        let script = &mut self.scripts[at];
        let held = saved.map_err(|message| error(&script.name, &message)).map(|()| {
            // After the run, where each counter's number is in it (`fusion/kept.rs`).
            let first = run.len().saturating_sub(script.counters.len());
            script.counted = run[first..].iter().map(|at| *at as usize).collect();
            match script.keeping.handed() {
                Some(Data::Numbers(last)) if same_numbers(last, &run[..first]) => Data::Numbers(last.clone()),
                _ => Data::Numbers(run[..first].into()),
            }
        });
        self.run = run;
        held
    }

    /// Puts the static fields back when the world keeps others than the module has: the
    /// game was put back to another moment (a snapshot, a seek, a rollback). Every
    /// script's are made again from what the world keeps, by value; a script the world
    /// keeps none for has its own as they are before any step.
    fn statics_back(&mut self, world: &World) -> Result<(), ScriptError> {
        let wanted: Vec<_> = self
            .scripts
            .iter()
            .map(|script| if script.saves { script.keeping.statics_wanted(world) } else { None })
            .collect();
        if wanted.iter().all(Option::is_none) {
            return Ok(());
        }
        let name = self.scripts[0].name.clone();
        let failed = |message: String| error(&name, &message);
        // What each is to hold: the world's, and for one that is as the world has it, its own.
        let mut helds = Vec::new();
        for (at, wanted) in wanted.into_iter().enumerate() {
            helds.push(match (self.scripts[at].saves, wanted) {
                (false, _) => None,
                (true, Some(held)) => held,
                (true, None) => Some(self.handed_out(at)?),
            });
        }
        let saving = |at: usize| self.scripts[at].saves;
        // The world's numbers as they are, or the numbers of its text (one put back from a save).
        let numbers: Vec<Option<Vec<f64>>> = helds
            .iter()
            .map(|held| match held {
                Some(Data::Numbers(numbers)) => Some(numbers.to_vec()),
                held => held.as_ref().and_then(Data::text).as_deref().and_then(frost_core::text_numbers),
            })
            .collect();
        if (0..helds.len()).all(|at| !saving(at) || numbers[at].is_some()) {
            // All of them are kept: the area is emptied, and the heap starts again.
            let answer = self.emptied().map_err(failed)?;
            if answer != 0 {
                return Err(stopped(&name, answer));
            }
        } else {
            // One is not: every class begins again, and those kept are then put back.
            self.unbegun();
            self.begun = false;
            self.begin(self.count)?;
        }
        for at in 0..helds.len() {
            if !self.scripts[at].saves {
                continue;
            }
            if let Some(numbers) = &numbers[at] {
                let entry = self.scripts[at].entry;
                let answer = self.put_back(entry, numbers).map_err(failed)?;
                if answer != 0 {
                    // A run of other fields than the module's (its first number, the mark):
                    // what another build of the game or of the engine kept (`fusion/kept.rs`).
                    let own = match self.handed_out(at) {
                        Ok(Data::Numbers(own)) => own.first().copied(),
                        _ => None,
                    };
                    let mut stopped = stopped(&self.scripts[at].name, answer);
                    if let ScriptError::Runtime { message, line, .. } = &mut stopped {
                        *message = match own {
                            Some(own) if numbers.first() != Some(&own) => "the world keeps the script's static fields as another build of the game or of the engine kept them, and this one cannot put them back: play the game from its start, or put back a moment this build kept".to_owned(),
                            _ => format!("as the script's static fields were put back: {message}"),
                        };
                        *line = None;
                    }
                    return Err(stopped);
                }
            }
            let held = self.handed_out(at)?;
            self.scripts[at].keeping.statics_are(Some(held));
        }
        Ok(())
    }
}

mod routes;

#[cfg(all(test, not(feature = "fusion-native")))]
mod tests {
    use super::*;

    fn door(words: &mut [usize; 13]) {
        words[7] = match words[6] {
            0 => 1,
            1 => 0,
            _ => (-12i32) as usize,
        };
    }

    #[test]
    fn runs_are_the_same_when_every_number_reads_the_same() {
        let run: Vec<f64> = (0..200).map(|at| at as f64 * 0.37).collect();
        let mut other = run.clone();
        assert!(same_numbers(&run, &other));
        assert!(!same_numbers(&run, &other[..199]));
        // A difference in any block, its last number, or past the last whole block.
        for at in [0, 63, 64, 130, 199] {
            other[at] = -1.0;
            assert!(!same_numbers(&run, &other), "a difference at {at}");
            other[at] = run[at];
        }
        // As `Data` compares: two not-a-numbers of other payloads are the same, zero and
        // negative zero are not.
        let (mut a, mut b) = (run.clone(), run);
        (a[70], b[70]) = (f64::NAN, f64::from_bits(0x7ff8_0000_0000_0123));
        assert!(same_numbers(&a, &b));
        assert_eq!(Data::Numbers(a.clone().into()), Data::Numbers(b.clone().into()));
        (a[5], b[5]) = (0.0, -0.0);
        assert!(!same_numbers(&a, &b));
        assert_ne!(Data::Numbers(a.into()), Data::Numbers(b.into()));
    }

    #[test]
    fn a_uses_line_names_each_part_s_columns_by_place() {
        let words: Vec<String> = "Body 0 2 Other 1 Body 4".split(' ').map(str::to_owned).collect();
        assert_eq!(used(&words, "Body", 2), [true, false, true, false, true]);
        assert_eq!(used(&words, "Other", 1), [false, true, false, false]);
        assert_eq!(used(&words, "None", 1), [false; 4]);
    }

    #[test]
    fn descriptions_validate_before_lending_and_stops_keep_the_script_line() {
        let mut world = World::new();
        let mut host = FusionHost::new(door);
        assert!(host
            .load("plain.cs", "using Coldwave;")
            .unwrap_err()
            .to_string()
            .contains("[FusionCompile]"));
        let description = format!(
            "compiled 0\nwants \nkeeps \n{}",
            schema(&world).lines().map(|l| format!("schema {l}\n")).collect::<String>()
        );
        host.load("main.cs", &description).unwrap();
        assert!(host.load("main.cs", &description).is_err());
        host.settle(&mut world).unwrap();
        let before = world.checksum();
        let error = host.step(&mut world, 1.0 / 60.0).unwrap_err();
        assert_eq!(error.script(), "main.cs");
        assert_eq!(error.line(), Some(12));
        assert_eq!(world.checksum(), before);

        let mut stale = FusionHost::new(door);
        stale.load("old.cs", &(description + "schema Ghost x:f32\n")).unwrap();
        assert!(stale.settle(&mut world).unwrap_err().to_string().contains("other components or fields"));
        let mut absent = FusionHost::new(|_| {});
        absent.load("missing.cs", "compiled 0\nwants \nkeeps \n").unwrap();
        assert!(absent.settle(&mut world).unwrap_err().to_string().contains("missing"));
    }
}
