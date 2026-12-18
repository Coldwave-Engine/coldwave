//! Column copies preserve scalar rounding, entity generations, order and change tracking.
use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

fn world() -> World {
    let mut world = World::new();
    let p = world
        .declare(
            Schema::new("P")
                .field("x", Value::F32(0.1))
                .field("n", Value::I32(3))
                .field("double", Value::F64(0.1))
                .field("word", Value::U32(u32::MAX))
                .field("on", Value::Bool(false))
                .field("text", Value::Str("a".into())),
        )
        .unwrap();
    world.declare(Schema::new("Empty")).unwrap();
    for _ in 0..32 {
        let e = world.spawn();
        world.insert(e, p).unwrap();
    }
    world
}
fn step(host: &mut ScriptHost, world: &mut World) {
    let map = InputMap::new();
    world.advance_change_tick();
    host.step(world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
}
const HELPERS: &str = r#"
local function values(xs)
    local b=buffer.create(#xs*8)
    for i,x in xs do buffer.writef64(b,(i-1)*8,x) end
    return b
end
local function at(b,i) return buffer.readf64(b,(i-1)*8) end
"#;
fn host(body: &str) -> ScriptHost {
    let mut host = ScriptHost::new();
    host.load("columns", &format!("{HELPERS}\nfunction step(dt) {body} end")).unwrap();
    host
}
const SCALAR: &str = r#"
    local ids=each("P")
    for _,e in ids do
        set(e,"P","x",get(e,"P","x")+dt)
        set(e,"P","n",get(e,"P","n")+1)
        set(e,"P","double",get(e,"P","double")+dt)
        set(e,"P","word",get(e,"P","word")-1)
        set(e,"P","on",not get(e,"P","on"))
        set(e,"P","text",get(e,"P","text")..".")
    end
"#;
const BULK: &str = r#"
    local ids,xs,ns,ds,ws=each("P", {"P.x","P.n","P.double","P.word"})
    for i,e in ids do
        buffer.writef64(xs,(i-1)*8,at(xs,i)+dt)
        buffer.writef64(ns,(i-1)*8,at(ns,i)+1)
        buffer.writef64(ds,(i-1)*8,at(ds,i)+dt)
        buffer.writef64(ws,(i-1)*8,at(ws,i)-1)
        set(e,"P","on",not get(e,"P","on"))
        set(e,"P","text",get(e,"P","text")..".")
    end
    set(ids,"P","x",xs) set(ids,"P","n",ns)
    set(ids,"P","double",ds) set(ids,"P","word",ws)
"#;
#[test]
fn columns_and_scalars_match_each_step_tracking_reload_and_restore() {
    for tracked in [false, true] {
        let mut a = world();
        a.track(tracked);
        let mut b = a.clone();
        let (mut scalar, mut bulk) = (host(SCALAR), host(BULK));
        for round in 0..20 {
            let tick = a.change_tick();
            step(&mut scalar, &mut a);
            step(&mut bulk, &mut b);
            assert_eq!(a.checksum(), b.checksum(), "round {round}");
            let p = a.component("P").unwrap();
            assert_eq!(
                a.changed_since(p, tick).collect::<Vec<_>>(),
                b.changed_since(p, tick).collect::<Vec<_>>()
            );
            if tracked && round == 0 {
                for e in a.query(&[p]) {
                    for field in ["x", "n", "double", "word", "on", "text"] {
                        let (old, new) = (a.blame(e, p, field).unwrap(), b.blame(e, p, field).unwrap());
                        assert_eq!(old.len(), new.len());
                        assert!(!new.is_empty());
                    }
                }
            }
            if round == 10 {
                a = world();
                a.track(tracked);
                b = a.clone();
                scalar.put_back(&a, "");
                bulk.put_back(&b, "");
                scalar.reload("columns", &format!("{HELPERS}\nfunction step(dt) {SCALAR} end")).unwrap();
                bulk.reload("columns", &format!("{HELPERS}\nfunction step(dt) {BULK} end")).unwrap();
            }
        }
    }
}
#[test]
fn a_snapshot_keeps_order_and_never_aliases_rows_or_new_entities() {
    let mut world = world();
    step(
        &mut host(
            r#"
        local ids,xs=each('P',{'P.x'}) local last=ids[#ids]
        despawn(ids[1]) local made=spawn('P')
        assert(made~=ids[1] and #ids==32 and at(xs,1)==at(xs,32))
        local ok,said=pcall(set,{ids[1]},'P','x',values{9})
        assert(not ok and string.find(tostring(said),'E0002',1,true),tostring(said))
        set({last,made,last},'P','x',values{4,5,6})
        assert(get(last,'P','x')==6 and get(made,'P','x')==5)
        local es,copied=each('P',{'P.x'})
        for i,e in es do assert(at(copied,i)==get(e,'P','x')) end
        local was=get(es[1],'P','x')
        buffer.writef64(copied,0,100) assert(get(es[1],'P','x')==was)
        local none,empty=each('Empty',{'P.x'})
        assert(#none==0 and buffer.len(empty)==0) set(none,'P','x',empty)
        local gone=spawn('P') despawn(gone)
        ok=pcall(set,{last,gone},'P','x',values{9,10})
        assert(not ok and get(last,'P','x')==9)
    "#,
        ),
        &mut world,
    );
}

#[test]
fn selected_components_filter_in_the_existing_query_order() {
    let mut world = world();
    world.declare(Schema::new("Q").field("y", Value::F32(2.0))).unwrap();
    step(
        &mut host(
            r#"
        for i=1,5 do spawn('P','Q') end
        spawn('Q')
        local plain=each('P','Q')
        local ids,ys,xs,again=each('P',{'Q.y','P.x','Q.y'})
        assert(#plain==5 and #ids==#plain)
        for i,e in ids do
            assert(e==plain[i] and at(xs,i)==get(e,'P','x') and at(ys,i)==get(e,'Q','y'))
        end
        buffer.writef64(ys,0,9) assert(at(again,1)==2)
        local only,z=each({'Q.y'}) assert(#only==6 and buffer.len(z)==48)
        local empty=each('P',{}) assert(#empty==#each('P'))
    "#,
        ),
        &mut world,
    );
}
#[test]
fn invalid_values_stop_at_the_same_write_as_a_scalar_loop() {
    for values in ["{8,0.5,10}", "{8,2147483648,10}", "{8,0/0,10}"] {
        let mut a = world();
        let mut b = a.clone();
        let body = format!(
            r#"local ids=each('P') local xs={values}
            local ok,said=pcall(function() REPLACE end)
            assert(not ok) state.said=tostring(said):match('field [^\n]*')"#
        );
        let mut scalar = host(&body.replace("REPLACE", "for i=1,3 do set(ids[i],'P','n',xs[i]) end"));
        let mut bulk = host(&body.replace("REPLACE", "set({ids[1],ids[2],ids[3]},'P','n',values(xs))"));
        step(&mut scalar, &mut a);
        step(&mut bulk, &mut b);
        assert_eq!(a.checksum(), b.checksum());
    }
}
#[test]
fn shapes_types_holes_and_metatables_are_checked_without_reentry() {
    let mut world = world();
    step(
        &mut host(
            r#"
        local e=each('P')[1]
        local trap={__index=function() error('metatable ran') end,__len=function() error('length ran') end}
        local ids=setmetatable({e},trap)
        set(ids,'P','x',values{7}) local es,xs=each('P',setmetatable({'P.x'},trap)) assert(at(xs,1)==7)
        for _,bad in {8,{},buffer.create(7),buffer.create(16)} do
            local ok=pcall(set,ids,'P','x',bad)
            assert(not ok and get(e,'P','x')==7)
        end
        for _,field in {'missing','text','on'} do
            assert(not pcall(each,'Empty',{'P.'..field}))
            assert(not pcall(set,{},'P',field,buffer.create(0)))
        end
        local holes=setmetatable({e,e,e},trap) holes[2]=nil
        local fields=setmetatable({'P.x','P.x','P.x'},trap) fields[2]=nil
        assert(not pcall(each,'P',fields))
        assert(not pcall(set,holes,'P','x',values{9,10,11}))
        assert(get(e,'P','x')==9)
        assert(not pcall(set,{e,{}},'P','x',values{12,13}))
        assert(get(e,'P','x')==12)
        local empty=spawn({name='empty'})
        local ok,said=pcall(set,{e,empty},'P','x',values{14,15})
        assert(not ok and string.find(tostring(said),'E0003',1,true),tostring(said))
        assert(get(e,'P','x')==14)
    "#,
        ),
        &mut world,
    );
}
#[test]
fn column_work_cannot_hide_behind_pcall() {
    let mut world = world();
    let mut host = host("local fields=table.create(1000001,'P.x') pcall(each,'P',fields)");
    let map = InputMap::new();
    let error = host.step(&mut world, &InputFrame::new(1, &map), &map, 0.1).unwrap_err();
    assert!(matches!(error, frost_script::ScriptError::StepBudget { .. }), "{error}");
}
#[test]
fn columns_keep_float_bits_and_integer_conversion_rules() {
    let mut world = world();
    step(
        &mut host(
            r#"
        local ids=each('P') local xs={-0.0,0/0,1/0,-1/0,0.1,1e40}
        local es={} for i=1,#xs do es[i]=ids[i] end
        set(es,'P','x',values(xs)) local _,read=each('P',{'P.x'})
        assert(1/at(read,1)==-math.huge and at(read,2)~=at(read,2))
        assert(at(read,3)==math.huge and at(read,4)==-math.huge)
        assert(at(read,5)==get(es[5],'P','x') and at(read,6)==math.huge)
        for _,bad in {-2147483648,2147483648,0.5,math.huge,0/0} do
            assert(not pcall(set,es[1],'P','n',bad))
            assert(not pcall(set,{es[1]},'P','n',values{bad}))
        end
        set({es[1],es[2]},'P','n',values{-2147483647,2147483647})
        assert(get(es[1],'P','n')==-2147483647)
    "#,
        ),
        &mut world,
    );
}

#[test]
fn the_reference_example_runs() {
    let example =
        include_str!("../reference.md").lines().find(|line| line.starts_with("`local ids")).unwrap();
    let example = example.trim_start_matches('`').trim_end_matches("`.");
    let mut world = World::new();
    let p = world.declare(Schema::new("Transform").field("x", Value::F32(1.0))).unwrap();
    let e = world.spawn();
    world.insert(e, p).unwrap();
    step(&mut host(example), &mut world);
    assert_eq!(world.get(e, p, "x").unwrap(), Value::F32(1.0 + 1.0 / 60.0));
}

#[test]
fn another_world_can_declare_the_same_names_in_another_order() {
    let mut a = world();
    let mut b = World::new();
    b.declare(Schema::new("Other")).unwrap();
    let p = b
        .declare(
            Schema::new("P")
                .field("n", Value::I32(3))
                .field("double", Value::F64(0.1))
                .field("word", Value::U32(u32::MAX))
                .field("x", Value::F32(0.1)),
        )
        .unwrap();
    let e = b.spawn();
    b.insert(e, p).unwrap();
    let mut host = host(
        r#"
        local ids,xs,ns=each('P',{'P.x','P.n'})
        for i,e in ids do
            assert(at(xs,i)==get(e,'P','x') and at(ns,i)==3)
            buffer.writef64(xs,(i-1)*8,2.5)
        end
        set(ids,'P','x',xs)
        for _,e in ids do assert(get(e,'P','x')==2.5) end
    "#,
    );
    for _ in 0..2 {
        step(&mut host, &mut a);
        step(&mut host, &mut b);
    }
}

#[test]
fn columns_preserve_double_precision_and_unsigned_bounds() {
    let mut world = world();
    step(
        &mut host(
            r#"
        local ids, ds, ws = each('P', {'P.double', 'P.word'})
        assert(at(ds,1) == 0.1 and at(ws,1) == 4294967295)
        local numbers = {0.1, 1e300, -0.0, math.huge, -math.huge, 0/0}
        local selected = {}
        for i=1,#numbers do selected[i]=ids[i] end
        set(selected,'P','double',values(numbers))
        local _,read=each('P',{'P.double'})
        for i,x in numbers do
            local scalar=get(ids[i],'P','double')
            assert(at(read,i)==scalar or (x~=x and scalar~=scalar and at(read,i)~=at(read,i)))
        end
        assert(1/at(read,3)==-math.huge)
        set({ids[1],ids[2]},'P','word',values{0,4294967295})
        for _,bad in {-1,4294967296,0.5,math.huge,0/0} do
            assert(not pcall(set,ids[2],'P','word',bad))
            assert(not pcall(set,{ids[1],ids[2]},'P','word',values{12,bad}))
            assert(get(ids[1],'P','word')==12 and get(ids[2],'P','word')==4294967295)
        end
        local none,ds,ws=each('Empty',{'P.double','P.word'})
        assert(#none==0 and buffer.len(ds)==0 and buffer.len(ws)==0)
        set(none,'P','double',ds) set(none,'P','word',ws)
    "#,
        ),
        &mut world,
    );
}
