# Run a relay

A relay lets players who are not on one network play together: each player's machine
sends its inputs to the relay, and the relay passes them to the others in the room. It
runs no game. One UDP port, one thread, one settings file.

> **Note.** The relay is in the engine's source, behind the build feature `relay`, and no
> download has it yet. A `frost` built with it
> (`cargo build --release -p frost_cli --features relay`) plays a game through a relay with
> `frost dev` and `frost run --headless` (`docs/multiplayer.md`, "A game through a relay").
> No exported player has it.

Every packet between a player and the relay is encrypted and authenticated, after
Glenn Fiedler's netcode standard (1.02): a key exchange with the relay's public key, which
the game pins, then ChaCha20-Poly1305 with a number that is never used twice. The relay
reads the inputs it passes on: this is not secrecy between the players of a room.

## 1. Make the key

```sh
frost relay --new-key --out /etc/frost/relay.key
```

prints `wrote a new key to /etc/frost/relay.key (only its owner may read it); fingerprint
1a2b3c4d`. The file is mode 600; the relay refuses a key file others may read. Never print
the key, never commit it, never put it in a variable: the fingerprint is what names it in
logs and in `--print-config`.

## 2. Write the settings file

Copy `tools/relay/relay.env.example` to `relay.env` (git ignores that name) and set the
key file. The same file is read by `frost relay --config relay.env`, by systemd's
`EnvironmentFile=` and by Docker's `--env-file`, as it is: `NAME=value` lines, `#`
comments, no quotes. A variable in the environment wins over the file.

```sh
frost relay --config relay.env --print-config
```

prints every setting in force and where it came from (`environment`, the file, or
`default`). The relay refuses to start, with a sentence, when the key file is missing,
is the example's `/path/to/relay.key`, is readable by others, or holds a short, repeated
or example key; and when it is `open` with no games named.

## 3. Decide who gets in

- **`FROST_RELAY_TOKENS=required`** (the default): a player needs a connect token from the
  game's own server to create, join or list rooms. Mint one with

  ```sh
  frost relay --config relay.env token --game com.example.duel@1.0 --create --user player-7
  frost relay --config relay.env token --game com.example.duel@1.0 --room K7MX2Q --ttl 30
  ```

  A token says which game, which room or "may create", a `user` text of up to 64 bytes
  the relay logs and never reads, and an expiry (30 s by default); it is signed with a
  key the relay's key derives. Its bytes, for a server in another language: version
  `1`; expiry in Unix seconds, 8 bytes little-endian; `1` to create or `0`; the room's
  code, 6 bytes (zeros to create); the game's length (1 byte) and text; the user's
  length and text; then the keyed BLAKE3 of all of it, keyed with the token key.
  Written as hex.

  The game's server needs only the token key, never the relay's own:
  `frost relay --config relay.env --token-key --out token.key` writes it (mode 600; it
  is `blake3::derive_key("coldwave relay 2026-12-19 connect token", key)`), and
  `frost relay token --token-key token.key --game …` mints with that file alone. A
  stolen token key lets its holder mint tokens; it does not let them read or forge a
  connection, which only the relay's key does.
- **`FROST_RELAY_TOKENS=open`**: anyone with the game (its id, version and the relay's
  public key) may create and join rooms, inside the limits below. Right for a jam game.
  The relay then serves only the games `FROST_RELAY_GAMES` names, and refuses to start
  without them. An open relay says the same sentence (`E0584`) for a code that names no room
  and for a room of other files or with no seat, so a guesser learns nothing of which
  codes are in use; codes are 6 of 31 symbols (about 887 million), and each address
  (an IPv6 /64 counts as one) has a few tries a second. A private room that must not be
  guessed wants tokens: a token names its room, and its holder is told what is wrong.

## 4. Run it

On Linux with systemd, a unit of its own user:

```ini
[Service]
ExecStart=/usr/local/bin/frost relay
EnvironmentFile=/etc/frost/relay.env
User=frost-relay
Restart=on-failure
NoNewPrivileges=yes
ProtectSystem=strict
```

In a container: `docker run --env-file relay.env -v /etc/frost/relay.key:/etc/frost/relay.key:ro -p 7777:7777/udp IMAGE frost relay`.

The relay writes JSON lines on standard output: `listening` with the key's fingerprint,
rooms made, players seated (with the token's `user`). No level has a key, a token or an
input.

## 5. Open the port

UDP 7777 (or `FROST_RELAY_LISTEN`'s), in the machine's firewall and the provider's
rules. Nothing else: there is no TCP port and no dashboard.

## 6. Point the game at it, and prove it

```sh
frost relay --config relay.env --public-key
```

prints the public key a game pins, and the fingerprint. From another machine, with the
same settings file:

```sh
frost relay --config relay.env --check relay.example.com:7777 --game com.example.duel@1.0
```

makes and lists a room, joins it with a second client, passes 60 steps of inputs both
ways, has two checksums that differ named, and leaves: `ok` on every line and exit
status 0 is "it works".

## Changing the key

Make a new key, set `FROST_RELAY_KEY_FILE` to it and `FROST_RELAY_KEY_OLD_FILE` to the
old one, and restart. Games that pin either public key connect, and tokens of either
key are taken. When every game in use pins the new key, remove the old one.

## Every setting

The settings file holds what a person sets; everything else keeps its default.

| Setting | Default | What it is for |
| --- | --- | --- |
| `FROST_RELAY_KEY_FILE` | none: **the relay refuses to start** | The relay's key: 64 hex digits, in a file only its owner reads |
| `FROST_RELAY_LISTEN` | `0.0.0.0:7777` | Where it is reached: one UDP port |
| `FROST_RELAY_TOKENS` | `required` | Who gets in: holders of a connect token, or (`open`) anyone with the game |
| `FROST_RELAY_GAMES` | none | `id@version` patterns between commas (`com.example.duel@1.*`); `open` needs it |
| `FROST_RELAY_KEY_OLD_FILE` | none | The key before, while games still pin it |
| `FROST_RELAY_MAX_ROOMS` | 1,000 | Memory and CPU: a room past it is refused in words |
| `FROST_RELAY_RATE_CLIENT` | `300,200000` | Datagrams and bytes a second one player may send; more are dropped and counted |
| `FROST_RELAY_RATE_ADDRESS` | `10,6,16` | One address's first datagrams in 10 s, rooms a minute, and players (16: players behind one router) |
| `FROST_RELAY_IDLE_S` | 60 | Seconds after which a player or room not heard from is let go |
| `FROST_RELAY_LOG` | `info` | `error`, `warn`, `info` or `debug` (`debug` has addresses) |

A room has 2 to 8 players, the engine's most. Recording matches to disk is not built yet.
