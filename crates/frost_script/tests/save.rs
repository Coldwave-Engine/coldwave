//! `save.*` through the host alone: tables go to and from whatever keeps the saves.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{Data, InputFrame, InputMap, Saves, World};
use frost_script::{ScriptError, ScriptHost};

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

/// Slots in memory, which refuse the slot named "full".
#[derive(Default)]
struct Shelf(RefCell<Vec<(String, Data)>>);

impl Saves for Shelf {
    fn get(&self, slot: &str) -> Result<Option<Data>, String> {
        Ok(self.0.borrow().iter().find(|(known, _)| known == slot).map(|(_, data)| data.clone()))
    }

    fn set(&self, slot: &str, data: Data) -> Result<(), String> {
        if slot == "full" {
            return Err("the shelf is full.".to_owned());
        }
        self.delete(slot)?;
        self.0.borrow_mut().push((slot.to_owned(), data));
        Ok(())
    }

    fn delete(&self, slot: &str) -> Result<(), String> {
        self.0.borrow_mut().retain(|(known, _)| known != slot);
        Ok(())
    }

    fn slots(&self) -> Vec<String> {
        self.0.borrow().iter().map(|(slot, _)| slot.clone()).collect()
    }
}

#[test]
fn a_script_keeps_tables_with_what_the_host_was_given_and_is_told_when_it_was_given_nothing() {
    let mut world = World::new();
    let shelf = Rc::new(Shelf::default());
    let mut host = ScriptHost::new();
    host.set_saves(shelf.clone());
    // At the top level too: nothing here needs the world.
    host.load(
        "keep",
        r#"
        save.set("profile", { best = 3, runs = { 1, 2 } })
        function step(dt)
            local kept = save.get("profile")
            assert(kept.best == 3 and kept.runs[2] == 2 and save.get("none") == nil)
            kept.best = 4
            assert(save.get("profile").best == 3, "a copy each time")
            save.set("other", {})
            assert(table.concat(save.slots(), ",") == "profile,other")
            save.delete("other")
        end"#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(shelf.slots(), ["profile"]);

    let refused = |kept: bool, call: &str| {
        let mut host = ScriptHost::new();
        if kept {
            host.set_saves(Rc::new(Shelf::default()));
        }
        host.load("bad", &format!("function step(dt) {call} end")).unwrap();
        step(&mut host, &mut World::new()).unwrap_err().to_string()
    };
    let said = refused(true, "save.set(\"full\", {})");
    assert!(said.contains("the shelf is full."), "{said}");
    let said = refused(true, "save.set(\"a\", { f = function() end })");
    assert!(said.contains("cannot hold `data.f`"), "{said}");
    let said = refused(true, "save.set(\"a\", \"text\")");
    assert!(said.contains("`save.set` keeps a table") && said.contains("but was given a string"), "{said}");

    let said = refused(false, "save.get(\"a\")");
    assert!(
        said.contains("`save.get` needs somewhere to keep saves, and this program gave the scripts none."),
        "{said}"
    );
}
