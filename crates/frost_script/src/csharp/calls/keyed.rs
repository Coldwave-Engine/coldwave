//! A `World.Set` by names done as the change by its key.
use super::*;

impl Calls {
    /// A `World.Set` by names, as the change by the key the names resolve to (from its site,
    /// with no name looked up again): the same checks, said the same way, and the same write
    /// as the change by names. None for a field no key is kept for, which is set by its names.
    pub(super) fn set_by_key(
        &mut self,
        world: &World,
        target: Target,
        numbers: &[f64],
        texts: &[String],
        line: u32,
    ) -> Option<Asked> {
        let text = |at: usize| texts.get(at).map_or("", String::as_str);
        let key = self.site_key(world, text(0), text(1))?;
        let (component, field) = world.field_at_key(key)?;
        if let Target::Real(entity) = target {
            if !world.has(entity, component) {
                return Some(Err(format!("the thing has no `{}`: give it the component first", text(0))));
            }
        }
        let value = value(numbers[2], numbers[3], texts.get(2))
            .and_then(|given| fitted(given, numbers[3], &field.default, &field.name));
        Some(value.map(|value| {
            self.change(Change::SetKey { thing: target, key, value }, line);
            Answer::Numbers
        }))
    }
}
