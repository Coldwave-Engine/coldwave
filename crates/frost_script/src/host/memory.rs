//! What the scripts' machine holds, and letting its garbage go when the system asks.

impl super::ScriptHost {
    /// How many bytes the machine holds now, as Luau counts them: the scripts' code and
    /// every value they keep, garbage not yet collected included.
    pub fn memory(&self) -> usize {
        self.lua.used_memory()
    }

    /// Collects the machine's garbage now, all of it, and answers how many bytes that let
    /// go: what a phone short of memory is given back at once, where Luau would give it
    /// back a little a step. Nothing a script can read changes: the sandbox has no
    /// `collectgarbage` and no finaliser, and when garbage goes was never a script's to know.
    pub fn collect(&mut self) -> usize {
        let before = self.lua.used_memory();
        // Twice: the first pass finishes a cycle under way, the second sees all of it.
        let _ = self.lua.gc_collect();
        let _ = self.lua.gc_collect();
        before.saturating_sub(self.lua.used_memory())
    }
}
