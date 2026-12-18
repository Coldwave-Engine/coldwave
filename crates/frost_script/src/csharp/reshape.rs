//! What a saved script's `[State]` struct keeps of the one before: each field by its name
//! and kind (`Name:kind`, as the generator lists them: `i32`, `f64`, `bool`, `thing`,
//! `list_f32`, and a struct's fields as `Outer.inner`). A field the new struct has under the
//! same name keeps its value when it still fits: any single value goes on as a number of the
//! new kind (`f32` to `i32` is cut to a whole number, as C# casts), a list goes on as a
//! list of numbers or of truths as it was. What does not fit starts as the new code writes
//! it, and what the new struct has no more is let go: each is said, never done silently.

/// How the struct changed, a sentence a field: what a reload says beside "state kept".
pub(super) fn reshaped(before: &[String], after: &[String]) -> Vec<String> {
    let split = |field: &String| field.split_once(':').map(|(name, kind)| (name.to_owned(), kind.to_owned()));
    let (before, after): (Vec<_>, Vec<_>) =
        (before.iter().filter_map(split).collect(), after.iter().filter_map(split).collect());
    let family = |kind: &str| match kind {
        "list_bool" => "a list of truths",
        kind if kind.starts_with("list_") => "a list of numbers",
        _ => "a value",
    };
    let mut said = Vec::new();
    for (name, was) in &before {
        match after.iter().find(|(known, _)| known == name) {
            None => said.push(format!("{name} let go: the struct has it no more")),
            Some((_, now)) if now == was => {}
            Some((_, now)) if family(now) != family(was) => said.push(format!(
                "{name} started again as written: it was {} ({was}) and is {} ({now})",
                family(was),
                family(now)
            )),
            Some((_, now)) => said.push(format!("{name} kept as {now}, which was {was}")),
        }
    }
    for (name, now) in &after {
        if !before.iter().any(|(known, _)| known == name) {
            said.push(format!("{name} new ({now}), as written"));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::reshaped;

    #[test]
    fn what_a_new_struct_keeps_and_lets_go_is_said_field_by_field() {
        let list = |fields: &[&str]| fields.iter().map(|field| (*field).to_owned()).collect::<Vec<_>>();
        let before =
            list(&["Score:i32", "Speed:f32", "Lives:i32", "Seen:list_bool", "Gone:thing", "At.x:f32"]);
        let after =
            list(&["Score:i32", "Speed:i32", "Lives:list_i32", "Seen:list_bool", "At.x:f32", "Wave:i32"]);
        assert_eq!(
            reshaped(&before, &after),
            [
                "Speed kept as i32, which was f32",
                "Lives started again as written: it was a value (i32) and is a list of numbers (list_i32)",
                "Gone let go: the struct has it no more",
                "Wave new (i32), as written",
            ]
        );
        assert!(reshaped(&before, &before).is_empty());
    }
}
