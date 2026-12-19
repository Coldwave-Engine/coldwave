//! The protocol's `net.` commands: see `catalogue/net.rs`.

use std::time::Duration;

use serde_json::{json, Value};

use super::peer::{Hands, Net};
use super::{link, refused, rollback, Counters, MOST_WINDOW};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

fn open(session: &Session) -> Result<(), RemoteError> {
    match session.net {
        Some(_) => Err(refused("E0544", "a session is open already: net.leave it first.".to_owned())),
        None => Ok(()),
    }
}

fn net(session: &mut Session) -> Result<&mut Net, RemoteError> {
    session
        .net
        .as_deref_mut()
        .ok_or_else(|| refused("E0544", "no session is open: net.host or net.join one first.".to_owned()))
}

/// The plan: the project's `[net]` table, with what the command gives in its place.
fn plan(session: &Session, args: &Args) -> Result<crate::project::Netted, RemoteError> {
    let mut plan = session.game.net;
    let number = |name: &str, low: u64, high: u64| -> Result<Option<u64>, RemoteError> {
        match args.get(name).and_then(Value::as_u64) {
            Some(n) if (low..=high).contains(&n) => Ok(Some(n)),
            Some(n) => Err(refused("E0544", format!("{name} is {low} to {high}, and {n} was asked for."))),
            None => Ok(None),
        }
    };
    if let Some(n) = number("delay", 0, 8)? {
        plan.delay = n;
    }
    if let Some(n) = number("window", 1, MOST_WINDOW)? {
        plan.window = n;
    }
    if let Some(n) = number("sync_every", 1, 600)? {
        plan.sync_every = n;
    }
    Ok(plan)
}

fn wait(args: &Args) -> Duration {
    Duration::from_millis(args.get("timeout_ms").and_then(Value::as_u64).unwrap_or(10_000))
}

pub(crate) fn net_host(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    open(session)?;
    let plan = plan(session, args)?;
    let address = match args.text("address") {
        "" => "127.0.0.1:0",
        address => address,
    };
    session.net = Some(Box::new(Net::host(session, address, plan)?));
    net_status(session, args)
}

pub(crate) fn net_join(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    open(session)?;
    let plan = plan(session, args)?;
    let address = args.text("address").parse().map_err(|_| {
        refused(
            "E0548",
            format!(
                "\"{}\" is not an address: write IP:PORT, as net.host answered it.",
                args.text("address")
            ),
        )
    })?;
    let token = args.get("token").and_then(Value::as_u64).unwrap_or(0);
    session.net = Some(Box::new(Net::join(session, address, wait(args), plan, token)?));
    net_status(session, args)
}

pub(crate) fn net_run(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let steps = args.get("steps").and_then(Value::as_u64).filter(|steps| (1..=36_000).contains(steps));
    let steps = steps.ok_or_else(|| refused("E0544", "steps is 1 to 36000.".to_owned()))?;
    let hands = match args.text("input") {
        "" | "held" => Hands::Held,
        "recorded" => Hands::Recorded,
        other => {
            return Err(refused(
                "E0544",
                format!("input is \"held\" or \"recorded\", and \"{other}\" was asked for."),
            ))
        }
    };
    session.running("net.run")?;
    let mut net = session
        .net
        .take()
        .ok_or_else(|| refused("E0544", "no session is open: net.host or net.join one first.".to_owned()))?;
    if let Some(begin_with) = args.get("begin_with").and_then(Value::as_u64) {
        if net.rollback.is_some() || !(1..=u64::from(net.players)).contains(&begin_with) || !net.host {
            session.net = Some(net);
            return Err(refused(
                "E0544",
                "begin_with is the host's, before the game begins: 1 to the game's players.".to_owned(),
            ));
        }
        net.begin_with = begin_with as u8;
    }
    net.until = args.get("until").and_then(Value::as_u64);
    let ran = net.run(session, steps, hands, wait(args));
    session.net = Some(net);
    ran?;
    net_status(session, args)
}

pub(crate) fn net_condition(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let loss = args.get("loss").and_then(Value::as_f64).unwrap_or(0.0);
    if !(0.0..=1.0).contains(&loss) {
        return Err(refused("E0544", format!("loss is a chance, 0 to 1, and {loss} was asked for.")));
    }
    let number = |name: &str, default: u64| args.get(name).and_then(Value::as_u64).unwrap_or(default);
    let condition = link::Condition {
        latency_ms: number("latency_ms", 0).min(10_000),
        jitter_ms: number("jitter_ms", 0).min(10_000),
        loss,
        seed: number("seed", 1),
        cut: match (
            args.get("cut_after_ms").and_then(Value::as_u64),
            args.get("cut_for_ms").and_then(Value::as_u64),
        ) {
            (Some(after), Some(lasting)) => Some((after, lasting)),
            (None, None) => None,
            _ => return Err(refused("E0544", "a cut is cut_after_ms and cut_for_ms together.".to_owned())),
        },
        duplicate: 0.0,
    };
    net(session)?.condition(condition);
    net_status(session, args)
}

pub(crate) fn net_desync(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let step = args.get("step").and_then(Value::as_u64).unwrap_or_default();
    let text = |name: &str| Some(args.text(name).to_owned()).filter(|text| !text.is_empty());
    let what =
        rollback::Tamper { entity: text("entity"), component: text("component"), field: text("field") };
    if what.entity.is_some() != what.field.is_some() || what.entity.is_some() != what.component.is_some() {
        return Err(refused(
            "E0544",
            "net.desync names a thing with all three of entity, component and field, or none.".to_owned(),
        ));
    }
    net(session)?.desync_at(step, what);
    net_status(session, args)
}

pub(crate) fn net_leave(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    net(session)?.leave();
    session.net = None;
    Ok(json!({"step": session.steps(), "checksum": format!("{:016x}", session.checksum())}))
}

pub(crate) fn net_status(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let net = net(session)?;
    let hex = |sum: u64| format!("{sum:016x}");
    let (played, confirmed, counters, sums) = match &net.rollback {
        Some(rollback) => {
            let sums = match args.get("sums").and_then(Value::as_bool) {
                Some(true) => rollback.sums().iter().map(|sum| hex(*sum)).collect(),
                _ => Vec::new(),
            };
            (rollback.played(), rollback.confirmed(), rollback.counters().clone(), sums)
        }
        None => (0, 0, Counters::default(), Vec::new()),
    };
    let condition = net.link.condition;
    let desync = net.desync.as_ref().map(|desync| {
        json!({
            "code": "E0542", "step": desync.step, "player": desync.peer, "here": hex(desync.here), "there": hex(desync.there),
            "part": desync.part, "thing": desync.thing, "value_here": desync.value_here, "value_there": desync.value_there,
            "written_here": desync.written_here.as_deref().and_then(|said| serde_json::from_str::<Value>(said).ok()),
            "written_there": desync.written_there.as_deref().and_then(|said| serde_json::from_str::<Value>(said).ok()),
        })
    });
    Ok(json!({
        "player": net.me,
        "players": net.players,
        "host": net.host,
        "address": net.link.address().map(|address| address.to_string()),
        "started": net.rollback.is_some(),
        "played": played,
        "confirmed": confirmed,
        "delay": net.plan.delay,
        "window": net.plan.window,
        "sync_every": net.plan.sync_every,
        "counters": {
            "steps": counters.steps, "rollbacks": counters.rollbacks, "replayed": counters.replayed,
            "deepest": counters.deepest, "wrong": counters.wrong, "stalls": counters.stalls,
            "late_sounds": counters.late_sounds, "stray_sounds": counters.stray_sounds, "slowest_us": counters.slowest_us,
        },
        "link": {
            "sent": net.link.sent, "dropped": net.link.dropped, "received": net.link.received,
            "latency_ms": condition.latency_ms, "jitter_ms": condition.jitter_ms, "loss": condition.loss,
        },
        "peers": net.peers.iter().map(|peer| json!({
            "player": peer.number, "address": peer.address.to_string(), "acked": peer.acked,
            "heard_ms": peer.heard.elapsed().as_millis() as u64, "left": peer.left.is_some(), "from": peer.left,
        })).collect::<Vec<_>>(),
        "desync": desync,
        "token": net.token,
        "open": net.open.iter().map(|(seat, from)| json!({
            "player": seat, "from": (*from != super::join::OPEN).then_some(*from),
        })).collect::<Vec<_>>(),
        "join": net.joined.as_ref().map(|joined| json!({
            "player": joined.player, "step": joined.step, "bytes": joined.bytes, "chunks": joined.chunks,
            "resent": joined.resent, "asked": joined.asked, "from": joined.from, "ms": joined.ms, "gave_up": joined.gave_up,
        })),
        "words": net.words(),
        "sums": sums,
    }))
}
