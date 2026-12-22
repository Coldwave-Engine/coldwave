//! Scene cells are parsed once, as ordinary scenes are. Only residency runs in core.
use crate::{error::RemoteError, game::Source, project::stream::Spec};
use frost_core::{Stream, World};
use std::path::{Path, PathBuf};

pub(crate) fn error(path: &Path, problem: impl Into<String>) -> RemoteError {
    RemoteError::Streaming { path: path.to_owned(), problem: problem.into() }
}

pub(crate) fn load(
    spec: &Spec,
    source: &Source,
    folder: &Path,
    world: &World,
    files: &mut Vec<PathBuf>,
) -> Result<(Stream, World), RemoteError> {
    let mut grid = spec.grid.clone();
    let mut trial = world.clone();
    for cell in &mut grid.cells {
        let file = folder.join(&spec.folder).join(format!("{}_{}.toml", cell.at[0], cell.at[1]));
        let text = source.read(&file)?;
        files.push(file.clone());
        if !frost_scene::includes(&text).map_err(|e| error(&file, e.to_string()))?.is_empty() {
            return Err(error(
                &file,
                "E0576 cells cannot include scenes; put shared things in the base scene",
            ));
        }
        let before: std::collections::BTreeSet<_> = trial.living().collect();
        // A fault of syntax is said as the cell's, as when the list of includes was read
        // from the whole text.
        frost_scene::load(&mut trial, &text).map_err(|error| match error {
            frost_scene::SceneError::Syntax { .. } => self::error(&file, error.to_string()),
            error => RemoteError::Scene { path: file.clone(), error: Box::new(error) },
        })?;
        for e in trial.living().filter(|e| !before.contains(e)) {
            let name = trial.name_of(e).expect("scene things have names");
            // Hierarchies and joints can outlive a cell; v1 asks for those in the base
            // scene instead of silently severing references when a cell drops.
            if !trial.parent_name(e).is_empty()
                || ["Joint", "Node"].iter().any(|p| trial.component(p).is_some_and(|c| trial.has(e, c)))
            {
                return Err(error(&file, format!("E0576 cell thing `{name}` has a parent, Joint or Node; keep connected things in the base scene")));
            }
            if let Some(p) = trial.place(e) {
                let second = if trial.component("Transform").is_some_and(|c| trial.field(c, "z").is_some()) {
                    2
                } else {
                    1
                };
                let at = [(p.at[0] / grid.size).floor(), (p.at[second] / grid.size).floor()];
                if at != cell.at.map(f64::from) {
                    return Err(error(&file, format!("E0576 `{name}` is outside its cell; write world coordinates inside this cell's half-open bounds")));
                }
            }
            cell.things.push((name.to_owned(), frost_core::stream_row(&trial, e)));
        }
        cell.things.sort_by_key(|(name, _)| {
            let e = trial.named(name).expect("just loaded");
            let body = trial.component("Body").is_some_and(|c| trial.has(e, c));
            (body, name.clone())
        });
        if cell.things.len() > grid.budget {
            return Err(error(&file, format!("E0576 cell has {} things, more than stream.budget {}; split the cell or raise the budget", cell.things.len(), grid.budget)));
        }
    }
    Ok((grid, trial))
}

#[cfg(feature = "protocol")]
pub(crate) fn read(
    session: &mut crate::Session,
    _: &crate::catalogue::Args,
) -> Result<serde_json::Value, RemoteError> {
    let state = frost_core::stream_state(&session.game.world).map(crate::commands::data_value);
    Ok(serde_json::json!({"step": session.steps(), "stream": state, "view": view(session)}))
}

/// The view ring as `stream.read` says it.
#[cfg(all(feature = "protocol", feature = "render"))]
fn view(session: &crate::Session) -> serde_json::Value {
    let ring = &session.game.painter.arriving;
    let (cpu, device, pending, whole) = ring.read();
    let budget = |bytes: u64| (bytes != u64::MAX).then_some(bytes);
    let budgets = ring.view.map(|view| (budget(view.memory), budget(view.device))).unwrap_or_default();
    serde_json::json!({
        "cpu_bytes": cpu,
        "device_bytes": device,
        "budgets": {"memory": budgets.0, "device": budgets.1},
        "pending": pending,
        "by_kind": {"picture": {
            "count": ring.ledger.entries.len(),
            "device_bytes": device,
            "levels_loaded": ring.ledger.loads,
            "loaded_bytes": ring.ledger.loaded_bytes,
        }},
        "whole": whole,
    })
}

#[cfg(all(feature = "protocol", not(feature = "render")))]
fn view(_: &crate::Session) -> serde_json::Value {
    serde_json::Value::Null
}

/// `stream.await`.
#[cfg(feature = "protocol")]
pub(crate) fn awaited(
    session: &mut crate::Session,
    args: &crate::catalogue::Args,
) -> Result<serde_json::Value, RemoteError> {
    let ms = args.get("timeout_ms").and_then(serde_json::Value::as_u64).unwrap_or(10_000);
    let started = std::time::Instant::now();
    #[cfg(feature = "render")]
    let (whole, loaded) =
        session.await_view(started + std::time::Duration::from_millis(ms)).map_err(|error| match error {
            RemoteError::Awaited { pending, first, .. } => RemoteError::Awaited { pending, first, ms },
            other => other,
        })?;
    #[cfg(not(feature = "render"))]
    let (whole, loaded) = (true, 0u64);
    let _ = ms;
    Ok(
        serde_json::json!({"whole": whole, "loaded_bytes": loaded, "ms": started.elapsed().as_secs_f64() * 1e3}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use frost_core::Value;

    fn game() -> Session {
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stream/game.toml")).unwrap()
    }

    #[test]
    fn route_replays_restores_and_keeps_bounded_live_things_and_changed_body() {
        let mut a = game();
        let mut b = game();
        let mut snapshot = 0;
        let mut later = Vec::new();
        let mut before = 0;
        let mut dropped = false;
        for step in 1..=1000 {
            a.step_recorded().unwrap();
            b.step_recorded().unwrap();
            assert_eq!(a.checksum(), b.checksum(), "step {step}");
            let count = a.game.world.entity_count();
            assert!(a.game.physics.sizes().0 <= 15, "resident bodies stay bounded");
            assert!(count <= 18, "live things must stay flat, step {step}: {count}");
            assert!(count <= before + 6 || step == 1, "entry budget");
            before = count;
            if step > 100 && step < 500 && a.game.world.named("body0").is_none() {
                dropped = true;
            }
            if step == 400 {
                snapshot = a.snapshot().unwrap().0;
            }
            if step > 400 {
                later.push(a.checksum());
            }
        }
        assert!(dropped);
        let w = &a.game.world;
        let e = w.named("body0").unwrap();
        assert_eq!(w.get(e, w.component("Transform").unwrap(), "x").unwrap(), Value::F32(40.0));
        a.restore(snapshot).unwrap();
        for (i, sum) in later.into_iter().enumerate() {
            a.step_recorded().unwrap();
            assert_eq!(a.checksum(), sum, "after restoring, step {}", i + 401);
        }
    }

    #[test]
    fn holds_migrants_deletions_and_moments_survive_reentry() {
        let mut s = game();
        s.step_recorded().unwrap();
        let world = &mut s.game.world;
        let transform = world.component("Transform").unwrap();
        let migrant = world.named("prop0").unwrap();
        world.set(migrant, transform, "x", Value::F32(96.0)).unwrap();
        world.despawn(world.named("prop1").unwrap());
        frost_core::stream_hold(world, 32.0, 32.0, true).unwrap();
        for _ in 1..200 {
            s.step_recorded().unwrap();
        }
        assert!(frost_core::stream_loaded(&s.game.world, 32.0, 32.0).unwrap());
        assert_eq!(s.game.world.named("prop0"), Some(migrant));
        frost_core::stream_hold(&mut s.game.world, 32.0, 32.0, false).unwrap();
        // Move beyond the home cell's guard ring: dropping home must not remove it.
        s.game.world.set(migrant, transform, "x", Value::F32(352.0)).unwrap();
        s.step_recorded().unwrap();
        assert!(!frost_core::stream_loaded(&s.game.world, 32.0, 32.0).unwrap());
        assert_eq!(s.game.world.named("prop0"), Some(migrant));
        s.game.world.despawn(migrant);
        for _ in 201..450 {
            s.step_recorded().unwrap();
        }
        assert!(!frost_core::stream_loaded(&s.game.world, 32.0, 32.0).unwrap());
        let moment = s.moment();
        let mut restored = game();
        restored.put_moment(&moment).unwrap();
        for _ in 450..1000 {
            s.step_recorded().unwrap();
            restored.step_recorded().unwrap();
            assert_eq!(s.checksum(), restored.checksum());
        }
        assert!(s.game.world.named("prop0").is_none());
        assert!(s.game.world.named("prop1").is_none());
    }

    #[test]
    fn queued_cells_bound_body_creation_and_hold_physics_until_ground_is_ready() {
        let mut s = game();
        let grid = s.game.stream.as_mut().unwrap();
        grid.load = 2;
        grid.budget = 3;
        s.step_recorded().unwrap();
        assert_eq!(s.game.physics.sizes().0, 3);
        let kept = s.snapshot().unwrap().0;
        let y = |s: &Session| {
            let w = &s.game.world;
            w.get(w.named("body0").unwrap(), w.component("Transform").unwrap(), "y").unwrap()
        };
        assert_eq!(y(&s), Value::F32(2.0), "physics waits for the rest of the ground");
        s.step_recorded().unwrap();
        assert_eq!(s.game.physics.sizes().0, 6);
        assert_eq!(y(&s), Value::F32(2.0));
        s.step_recorded().unwrap();
        assert_eq!(s.game.physics.sizes().0, 9);
        assert!(matches!(y(&s), Value::F32(n) if n < 2.0));
        let sum = s.checksum();
        s.restore(kept).unwrap();
        s.step_recorded().unwrap();
        s.step_recorded().unwrap();
        assert_eq!(s.checksum(), sum, "pending cells survive restore too");
    }

    #[test]
    fn missing_duplicate_outside_and_oversized_cells_are_refused() {
        let make = |cell: &str, budget: usize| {
            Session::from_files(Path::new("game.toml"), [
            ("game.toml".into(), format!("scene = \"base.toml\"\n[stream]\nfolder = \"cells\"\ncells = [\"0_0.toml\"]\nsize = 64\nbudget = {budget}\n")),
            ("base.toml".into(), "[camera]\nTransform = {}\nCamera = {}\n".into()),
            ("cells/0_0.toml".into(), cell.into()),
        ])
        };
        for (text, budget) in [
            ("[camera]\nTransform = {}", 256),
            ("[x]\nTransform = { x = -1 }", 256),
            ("[a]\nTransform = {}\n[b]\nTransform = {}", 1),
        ] {
            assert!(make(text, budget).is_err());
        }
        let missing = Session::from_files(
            Path::new("game.toml"),
            [
                (
                    "game.toml".into(),
                    "scene = \"b.toml\"\n[stream]\nfolder = \"cells\"\ncells = [\"0_0.toml\"]\nsize = 64\n"
                        .into(),
                ),
                ("b.toml".into(), String::new()),
            ],
        );
        assert!(missing.is_err());
    }
}
