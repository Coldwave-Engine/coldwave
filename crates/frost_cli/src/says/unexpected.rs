//! The first occurrence of each unsaid part, across the whole recording.
use super::{same, unsaid, RunError, Said, Session};
use serde_json::Value;
use std::path::Path;

#[derive(Default)]
pub(super) struct Unexpected {
    parts: Vec<Said>,
    found: Vec<(String, Value)>,
}

impl Unexpected {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn collect(
        &mut self,
        game: &Path,
        step: u64,
        old: &mut Session,
        new: &mut Session,
        said: &[Said],
        again: &dyn Fn() -> Option<Session>,
    ) -> Result<(), RunError> {
        loop {
            let mut covered: Vec<Said> = said.iter().map(Said::afresh).collect();
            covered.extend(self.parts.iter().map(Said::afresh));
            let active: Vec<&str> =
                covered.iter().filter(|s| s.from <= step).map(|s| s.part.as_str()).collect();
            if same(old, new, None, &active) {
                break;
            }
            let unknown = || None;
            let trace: &dyn Fn() -> Option<Session> = if self.found.len() < 10 { again } else { &unknown };
            let found = unsaid(game, step, old, new, &covered, trace)?;
            let mut parts: Vec<String> = found.1["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            if let Some(part) = found.1["part"].as_str() {
                parts.push(part.to_owned());
            }
            parts.retain(|part| !self.parts.iter().any(|s| s.part == *part));
            if parts.is_empty() {
                break;
            }
            self.parts.extend(parts.iter().filter_map(|part| Said::read(part).ok()));
            self.found.push(found);
        }
        Ok(())
    }

    pub(super) fn first(&self) -> Option<(String, Value)> {
        self.found.first().cloned()
    }

    pub(super) fn details(&self) -> Vec<Value> {
        self.found.iter().map(|(_, detail)| detail.clone()).collect()
    }

    pub(super) fn suggestion(&self, said: &[Said]) -> String {
        let mut parts: Vec<String> = said
            .iter()
            .map(|s| match (s.from, s.over) {
                (_, true) => s.written_over(),
                (0, false) => s.part.clone(),
                (from, false) => format!("{}@{from}", s.part),
            })
            .collect();
        for part in &self.parts {
            parts.retain(|written| !written.starts_with(&format!("{}@", part.part)));
            if !parts.contains(&part.part) {
                parts.push(part.part.clone());
            }
        }
        parts.join(",")
    }

    pub(super) fn describe(&self, line: &mut String, said: &[Said]) {
        if self.found.is_empty() {
            return;
        }
        for (detail, _) in self.found.iter().skip(1).take(9) {
            line.push_str(&format!("\n  {detail}"));
        }
        if self.found.len() > 10 {
            line.push_str("\n  Showing at most 10 unexpected parts; --says includes every part found.");
        }
        line.push_str(&format!("\nhelp: if meant, --says {}", self.suggestion(said)));
    }
}
