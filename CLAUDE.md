# Coldwave: instructions for Claude Code

The shared agent instructions are the source of truth. Do not duplicate them here.

@AGENTS.md
@DISCIPLINE.md

## Claude Code specifics

- **Plan first** for any change that touches more than one crate or any public API. State
  which layer each touched crate is in and confirm no dependency points sideways or up.
- **Subagents** are for independent work such as porting an importer or writing tests for
  one crate. Give each one a single crate as its boundary.
- **Verification** means running `frost check`, `frost test` and `frost budgets` and quoting their
  output.
- **Commits and pull requests** only when asked. Each pull request answers the no-bloat test
  and ticks the definition of done from `DISCIPLINE.md`.
- **Keep this file short.** New rules go in `DISCIPLINE.md`; new agent guidance goes in
  `AGENTS.md`. This file holds only what is specific to Claude Code.
