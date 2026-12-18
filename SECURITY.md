# Security

## Reporting a problem

Please do not open a public issue for a security problem. Report it privately through
GitHub: the repository's **Security** tab, then **Report a vulnerability**. Only the
maintainers see it.

Say what is affected (`frost`, an exported player, the protocol, a web export), the
version (`frost --version`), and the steps or the files that show it. We aim to answer within
five working days, keep you told while we fix it, and credit you in the release notes
unless you would rather not be named.

## What is supported

Coldwave is pre-release. Fixes go into the main line and the next release; older
revisions are not patched.

## What counts

The engine's own trust boundaries, in particular:

- **A game's files.** A player loads a game's scenes, scripts, pictures, models, sounds
  and fonts. Scripts run in a sandbox (Luau with no file, network or process access; a
  script that never ends or allocates without bound is stopped). A file that makes the
  player or the cook read or write out of bounds, escape the sandbox or run code is a
  security problem.
- **The protocol.** `frost serve`, `frost dev` and `frost mcp` listen on 127.0.0.1 only,
  and a connection must present the session's token. Reaching a session from another
  machine, or without its token, or a read-only hand changing the game, is a security
  problem.
- **A web export.** The page runs the player with no `eval` and fetches only the game's
  own files.

Not in scope: a game's own logic, and a person running a game or a script they chose to
trust with `frost` on their own machine.
