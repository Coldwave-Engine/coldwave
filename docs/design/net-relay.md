# A relay you host: one socket, one thread, many games

Status: design, written 19 Dec 2026 for review. Steps 1 to 3 of section 10 are built:
the `Transport` seam; `frost relay` behind the `relay` feature, reading its socket
through `quinn-udp`; and its security (section 4), on the crates `net-relay-deps.md`
names. It is measured in `docs/multiplayer.md`, "Through one relay", and deployed by
`docs/guide/guides/relay.md`. A game plays through it: a seat is a second
`Transport` under the session's `Link` (`relay/seated.rs`; `docs/multiplayer.md`, "A
game through a relay"). Numbers are from `docs/multiplayer.md` (one Apple M4 Max, loopback).

Play today is a full mesh over UDP: every peer a socket and a reading thread, 2 to 8
players, each sending to every other. That needs every player reachable by every other,
which the open internet does not give, and it has no place where a browser can come in.
This is the design of the one program that fixes both: `frost relay`, which a person
runs on a machine of their own. No account with us, nothing of ours on the way, no code
to write: it is set up by settings alone, and a coding agent can deploy it from the page
outlined in section 9.

The game is deterministic and the peers send inputs only. So the relay is not a pipe
that copies bytes: it is **a peer that plays no player and holds every input**. Most of
what follows is that one idea.

## 1. The seam: a transport

`net/link.rs` already is the seam ("a relay will be another `Link`"). It becomes a
trait with the four calls the session makes today, and nothing above it changes:

```rust
pub(crate) trait Transport {
    fn send(&mut self, to: Address, bytes: &[u8]);
    fn receive(&mut self, buffer: &mut [u8]) -> Option<(usize, Address)>;
    fn flush(&mut self);
    fn address(&self) -> Option<Address>;
}
```

`Address` is a socket address or a seat in a room. The kinds:

| Kind | What it is | When |
| --- | --- | --- |
| `Link` | A UDP socket and its reading thread, peer to peer. What exists | Now: a local network, tests |
| `Relayed` | One UDP socket to a relay; every other player is a seat behind it | With the relay |
| `Line`'s other half | The same room from a browser, which has no UDP: a WebSocket, a message a datagram (`relay/web.rs`, `frost_platform`'s `line.rs`), the framing ours | Built, 22 Dec 2026 |
| WebTransport | Datagrams from a browser | After, and a dependency: a decision of its own |
| A platform's own | A store's or a console's relay network, behind the same four calls | When a game needs one |

A session behind `Relayed` has no peers but the relay, which rules every player's inputs
and brings them (`relay/seat.rs`; section 8, "As built"). Rollback, checksums and the moment
of a late joiner are the code the mesh runs.

## 2. One socket, one thread

The relay binds one UDP socket and reads it in one thread: a blocking read with a 1 ms
timeout for its timers, then every datagram waiting, until there is none. The standard
library does this; no event library is needed for one socket.

- **Clients are a flat array.** A client is a slot: its address, its room and seat, its
  keys and counters, the newest datagram number each way, what it acknowledged of each
  player, and a buffer of its own for writing. A slot is found by address through one
  map from address to slot number (the standard library's, whose hash is keyed, so
  chosen addresses cannot crowd it). Rooms are a second flat array of seats' slot numbers.
- **No allocation a datagram.** Read into one buffer, parsed in place (`wire::read_with`),
  written into the slot's buffer (`wire::write_input`): the code of 19 Dec.
- **No thread a client.** The mesh's cost by the datagram went from 18 µs to 42 between
  2,000 and 4,000 reading threads, and a process has 9,216 threads at most. One thread
  that reads until the socket is empty wakes once for many datagrams.

More cores, when one is full: several relay processes on several ports, a room on one
of them. No shared state, so no locks; not threads in one process.

## 3. Fewer datagrams, before any batching

In a mesh of n players a step is n × (n − 1) datagrams. Through the relay each client
sends one datagram a step (its inputs, acknowledged to the relay) and is sent one (every
other player's inputs it has not acknowledged, in one datagram, as a new message kind
holding several players' runs): 2n a step.

| Players | Mesh, datagrams a step | Relay | Relay, datagrams a second a room |
| ---: | ---: | ---: | ---: |
| 2 | 2 | 4 | 240 |
| 4 | 12 | 8 | 480 |
| 8 | 56 | 16 | 960 |

By tonight's count a datagram sent and read costs 18 µs of CPU, 92% of it the system's,
with a thread woken for each. Taking all 18 for the relay's share (it is an upper
bound: half of each datagram's path is the client's machine) one core carries 55,000
datagrams a second: 230 rooms of two or 57 rooms of eight. That is a floor to be
measured, not a claim: the first thing built is `scripts/netscale relay`, the
connection-count reports the maintainers asked for (1,000, 10,000, 100,000 scripted clients
against one relay; inputs a second, CPU, memory, the spread of latency, where it stops).

**Batching** is calls that carry many datagrams: `recvmmsg` and `sendmmsg` on Linux,
nothing public on macOS. It needs new `unsafe` or a dependency that wraps it, in
`frost_platform`, and a second code path that only Linux runs. What it would win is the
entry into the system once for many datagrams; it does not remove the system's work
for each packet. Tonight's numbers do not say how the 18 µs divide between the two,
so the order is: build one socket and one thread in safe Rust, measure, and decide on
batching with that table in hand.

**As built** (19 Dec 2026): measured at 4 to 6 µs a datagram through one relay thread,
which is full at about 2,000 clients (`docs/multiplayer.md`, "Through one relay"). The
maintainers then took `quinn-udp`, in `frost_remote` behind the `relay` feature rather
than in `frost_platform`: it reads 32 datagrams a call on Linux and one on macOS. Sends
stay one call each, since every datagram goes to another client. In a room of two a new
input is sent on to the other player as it comes (one datagram out for one in, as an
answer is, and half the wait); in larger rooms the sender is answered, since sending on
would be n - 1 datagrams for one.

## 4. Security, decided before the first packet

The reference is Glenn Fiedler's netcode standard (version 1.02, public, BSD 3-Clause):
connect tokens, a challenge before any state, every packet encrypted and authenticated
with a number that is never used twice. We write our own code from the written standard
and say where we leave it. Cryptography is never ours: an AEAD (ChaCha20-Poly1305), a
key exchange (X25519) and a hash are new dependencies in pure Rust, each a maintainers'
decision under `DEPS.md` before any of this is built.

- **One secret.** 32 random bytes, in the file `FROST_RELAY_KEY_FILE` names. From it the relay derives its
  key-exchange key pair and the key that signs connect tokens. The public half is safe
  to print and is what a game pins (`[net] relay = "host:port"`, `relay_key = "..."`),
  so a player's machine knows it talks to this relay and no other.
- **Every packet is encrypted and authenticated** between a client and the relay,
  with keys of that connection alone and a datagram number as the nonce; a number seen
  before is dropped. The relay reads inputs (it records and compares them), so this is
  not secrecy between players, and does not claim to be.
- **No amplification.** A client's first datagram is padded to 1,200 bytes. Until the
  client has echoed a challenge (a small stateless cookie over its address and the
  time), the relay keeps nothing for it and never answers with more bytes than it was
  sent. Anything malformed gets no answer at all.
- **Connect tokens.** A token says: this game id and version, this room or any, an opaque
  `user` of up to 64 bytes, the numbers of what they own, and an expiry (30 s by default).
  It is signed (HMAC-SHA256, version 2) with a key the relay's key derives.
  `FROST_RELAY_TOKENS=required` is the default: no token, no room.
  Where we leave the standard: its token carries the session keys and so needs a web
  backend to hand it out over HTTPS; ours rides inside a connection already encrypted
  by the key exchange, so a game with no backend can run `open` (below) with the same
  packets.
- **As built** (`net/relay/secure.rs`, `handshake.rs`, `token.rs`). The client makes a
  key pair for the connection; its first datagram (padded to 1,200 bytes) carries the
  cookie, its public key and the question (game, files, create, join or list, token)
  sealed with a key both ends derive from X25519 and the relay's public key, which the
  client pins. The cookie is a keyed BLAKE3 of the address, a 10-second window and the
  client's public key; until it comes back the relay keeps nothing and answers with
  19 bytes. With it, the relay opens the question (with its key, or `KEY_OLD`'s), checks
  the token and answers sealed. From then every packet is the 11-byte header in the
  clear, an 8-byte number and the body encrypted, with a 16-byte tag over all of it; a
  number seen, or 64 behind the newest, is dropped. Keys: BLAKE3 `derive_key` with a
  dated context for each purpose (exchange, tokens, fingerprint), and for a connection
  64 bytes of XOF over the shared secret, both public keys and 32 bytes the relay picks
  for it, one key each way. Those 32 bytes travel in the clear at the head of the sealed
  answer and are under its tag: as netcode.io's server mints the session's keys, the
  relay gives each connection something fresh, so a first datagram sent again by an
  observer within the cookie's window makes a connection of other keys and never
  reuses a key with a number (an independent review proved that it did before).
- **What is counted, and when** (after that review). Nothing is kept for an address
  until its cookie comes back, so forged sources neither shut a real address out nor
  grow the rate table; the table keeps at most 65,536 addresses, an IPv6 address
  counts by its /64 and a v4-mapped one as IPv4. A seated client's datagram is opened
  before it counts against that client's rate, and its question sent again is answered
  again only when it is the same question (key and tag). A room's input width is said
  in the question that makes it, at most 32 actions and whether the pointer is held (a game of more is refused in words,
  `E0588`, by its client before it asks and by the relay), and a seat's memory is had
  when it is seated; every number
  from the wire is added with a check, and a datagram that would overflow is dropped.
- **Minting a token.** `frost relay token --game ID [--room CODE] [--user TEXT] [--own 1,7]
  [--ttl 30]` prints one, reading the key as the relay does. The format is written in
  the relay's guide with three tokens to hold a signer to, so a game server or lobby in any
  language mints one with a standard library call. The key never leaves the owner's
  machines; a player only ever holds a token. A game's server holds only the token
  key, which `frost relay --token-key --out FILE` writes alone.
- **Open mode** is a choice written down: `FROST_RELAY_TOKENS=open` lets anyone with
  the game (its id, version and the relay's public key) create and join rooms, inside
  the limits. Right for a jam game; the deploy page says what it exposes.

## 5. Every setting

Environment variables, or the same lines in one file of the `.env` format (`frost relay
--config relay.env`), which systemd's `EnvironmentFile=` and Docker's `--env-file` read
as they are; the environment wins. Nothing else configures the relay. `frost relay
--print-config` shows each value in force and where it came from, a key only by its
fingerprint. `tools/relay/relay.env.example` holds only what a person sets (the key
file, the address, who gets in, the games); every setting, with its default, is the
table in `docs/guide/guides/relay.md`, the one place it is written.

Left out of the first version, for want of a clear use: a key in a variable (a
variable's value is seen by `docker inspect` and the process's children; a file of mode
600 is not), a room size below the engine's 8, spectators, and recordings (not built).

Limits are on by default and every refusal has a code and a sentence, as the engine's do.

## 6. Secrets

- Read from a file only (`FROST_RELAY_KEY_FILE`). A key file readable by other users is
  refused, in words, as are the example's path, a short key, one byte repeated, and the
  key our documents print.
- Never printed: not at start, not in `--print-config`, not in a log at any level, not
  in an error. A fingerprint (8 hex digits of a derived hash) is what identifies a key.
- Never in the repository: `relay.env` is ignored, and `frost relay --new-key --out
  FILE` writes a new key with mode 600, or to standard output for a secrets manager.
- Changing the key: `FROST_RELAY_KEY_FILE` names the new one and
  `FROST_RELAY_KEY_OLD_FILE` the old; questions sealed to either and tokens of either
  are taken until the old file is removed. Games pin the new public key in their next
  version.

## 7. Rooms, and nothing more

In the same program, over the same encrypted packets:

- **create**: a game id and version, the hash of the game's files, how many players,
  listed or not. Answers a short code: 6 characters of 31 that cannot be mistaken for
  each other. Guessing is held by the address limit.
- **join** by code: with tokens, refused in words for other files (`E0541`), no seat
  (`E0546`), another version (`E0570`): the host's refusals of today, said by the
  relay. An open relay says one sentence (`E0584`) for every join it refuses, so a
  guesser cannot tell a code in use from one that is not.
- **list**: the listed rooms of one game id that have a seat, as many as fit one
  datagram, newest first.

No accounts, no friends, no leaderboards, no storage, and none later: a game that wants
them uses a service made for them, and plugs in at two points. Going in, its own
backend mints the connect token and puts its user's id in `user`, which the relay
carries into the room's events and the recording and never interprets. Coming out, the
relay's log lines (room made, player joined, match ended with its recording's name and
hash) are what that service reads. The relay calls no one.

## 8. What the relay gives because the game is deterministic

- **Every match is recorded, as inputs.** The relay holds each player's input of each
  step, since it passes them on. Written out, that is the recording `frost test` and
  `input.history` already read: a few bytes a step, the whole match, replayable to the
  bit on any machine with the game's files.
- **A desync is named.** Clients send the world's checksum every `sync_every` steps
  as they do now. The relay compares them and says the first step at which one player
  differs, and which; the two then name the part, the thing and the value between
  themselves through it, by the exchange that exists.
- **Spectators** are clients with no seat: sent every player's inputs from the
  recording and then as they come, behind by a delay the room sets. They play the game
  themselves; the relay sends no pictures and no world.
- **Late join** from the recording: a joiner is sent a moment of the game by a player
  as today (`net/join.rs`) and the inputs since from the relay, which has them all; or,
  with no moment, the inputs from step 1, and plays up to the others.
- **A result can be checked** without a game server: a leaderboard service plays the
  recording headless and reads the score from the world. Not the relay's work; made
  possible by its file.

What the relay does not do: simulate, judge or load any game.

**As built** (23 Dec 2026), the relay does one thing more than hold inputs: it rules them.
A seat has one input a step, the one that came in time, else what it held last, else
"nobody" (`relay/clock.rs`, whose top is the rule). So no session waits for another, a seat
goes on with the game's bot when its person is gone, and a late joiner needs no agreement
with anyone: it is sent the ruled inputs, and past the last 512 steps of them the game's
moment by a player who is there (`relay/moment.rs`). What a session among peers settles with
every other (who is dropped, from which step, the acknowledgements), a session in a room
does not have. Spectators and recordings are not built.

## 9. "Deploy it": the page an agent follows

`docs/guide/guides/relay.md`, each step a command and the line it must print:

1. **Get `frost`** for the machine (the release's download and its sha256).
2. **Make the key**: `frost relay --new-key --out /etc/frost/relay.key` (mode 600). Never
   echo it, never commit it; note its fingerprint.
3. **Decide who gets in**: tokens (the default; step 7) or `open` with
   `FROST_RELAY_GAMES` set. The page says what each exposes.
4. **Check the settings before running**: `frost relay --check` reads them, refuses a weak
   key or an open relay with no games, binds the port and lets it go. One line a check.
5. **Run it**, one of two ways. On plain Linux: the systemd unit on the page (a user of
   its own, the key by `LoadCredential`, `Restart=on-failure`, no write access but the
   recordings folder). In a container: the image is the one binary; the key comes as a
   mounted secret (`FROST_RELAY_KEY_FILE`), the port as `-p 7777:7777/udp`.
6. **Open UDP 7777** in the firewall and the provider's rules. Nothing else: there is
   no TCP port, no dashboard.
7. **Point the game at it**: `frost relay --public-key` prints the two lines for the
   game's `[net]` table; with tokens, the page shows minting one from the game's backend.
8. **Prove it**: `frost relay --check HOST:PORT` from another machine makes the
   connection, creates a room, joins it with a second client, plays 60 steps of inputs
   both ways, compares the checksums, reads the recording's length back and leaves.
   `ok` on every line and exit status 0 is "it works"; a failing line says what to
   change. `frost doctor` gains the same lines when a game names a relay.

The skill is `frost-relay`, beside the others `frost skills` writes: when to use it (a
game needs players who are not on one network), these eight steps, the three things
never done (print or commit the key; run `open` without naming the games; add a port),
and how to read `--check`. It holds no logic of its own: every step is a command above.

## 10. Order of work, and what is left open

1. `Transport` as a trait with `Link` as its one kind: no behaviour changes, every net
   test passes unchanged.
2. The relay as a peer that holds every input, with no security, on loopback only,
   behind a feature: `scripts/netscale relay` and the connection-count reports.
3. The dependencies' decision; then handshake, tokens, limits; then rooms.
4. Recording to disk, the checksum compare, spectators, late join from the recording.
5. The deploy page, `--check`, the skill. Then a browser's transport.

Open, for the maintainers: the three cryptography crates; the default port; whether
`open` mode exists at all in the first version; whether a relay's recordings need the
players' consent said in the game (they hold inputs, a `user` text and times; no
address).
