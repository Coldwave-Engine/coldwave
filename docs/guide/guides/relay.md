# Run a relay

A relay lets players who are not on one network play together: each player's machine
sends its inputs to the relay, and the relay passes them to the others in the room. It
runs no game. One UDP port, one more for browsers, one thread, one settings file.

A game names its relay in its project file, and a link to its page is then a room:

```toml
id = "com.example.duel"

[net]
relay = "wss://relay.example.com"
relay_key = "…"                    # what `frost relay --public-key` prints
```

The relay is `frost relay`, in every downloaded `frost` since 0.5.4. The download is for macOS:
for a Linux server, [build it from source](../start/install.md#or-build-it-from-source).
Playing through a relay needs nothing: every `frost` and every exported game that names one can.

Every packet between a player and the relay is encrypted and authenticated, after
Glenn Fiedler's netcode standard (1.02): a key exchange with the relay's public key, which
the game pins, then ChaCha20-Poly1305 with a number that is never used twice. The relay
reads the inputs it passes on: this is not secrecy between the players of a room.

## Try it on your own machine first

One port number serves both kinds of player, UDP for programs and TCP for pages:

```sh
frost relay --new-key --out relay.key
cat > relay.env <<END
FROST_RELAY_KEY_FILE=relay.key
FROST_RELAY_LISTEN=127.0.0.1:8080
FROST_RELAY_WEB=127.0.0.1:8080
FROST_RELAY_TOKENS=open
FROST_RELAY_GAMES=com.example.duel@*
END
frost relay --config relay.env --public-key     # the project's relay_key
frost relay --config relay.env                  # runs until you stop it
```

The project then says `relay = "ws://127.0.0.1:8080"` under `[net]`. Export it for the web,
serve the folder on this machine, and open the page twice: the first makes the room, the
second opens the first one's address. The rest of this page is for a relay others reach.

## 1. Make the key

```sh
frost relay --new-key --out /etc/frost/relay.key
```

prints `wrote a new key to /etc/frost/relay.key (only its owner may read it); fingerprint
1a2b3c4d`. The file is mode 600; the relay refuses a key file others may read. Never print
the key, never commit it, never put it in a variable: the fingerprint is what names it in
logs and in `--print-config`.

## 2. Write the settings file

Write `relay.env` as above, with your key file and address (the engine's source has a
commented one, `tools/relay/relay.env.example`), and do not commit it. The same file is read
by `frost relay --config relay.env`, by systemd's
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
  game's own server: a text that says who they are and what they own, signed so that a page
  cannot make one up. Try it with one of your own making:

  ```sh
  frost relay --config relay.env token --game com.example.duel@1.0 --user player-7 --own 1,7
  frost relay --config relay.env token --game com.example.duel@1.0 --room K7MX2Q --ttl 30
  ```

  The first lets its holder make a room, be put in any, or join one by its code; the second
  only into that room. What is in it, and how a server signs one, is
  [below](#the-connect-token).
- **`FROST_RELAY_TOKENS=open`**: anyone with the game (its id, version and the relay's
  public key) may create and join rooms, inside the limits below. Right for a jam game
  with no server, and for a game whose shop may be down while the game may not: who brings
  no token plays and owns nothing. A token that is brought is checked here too, and a bad
  or an old one is refused in words (`E0585`), never taken for none.
  The relay then serves only the games `FROST_RELAY_GAMES` names, and refuses to start
  without them. An open relay says the same sentence (`E0584`) for a code that names no room
  and for a room of other files or with no seat, so a guesser learns nothing of which
  codes are in use; codes are 6 of 31 symbols (about 887 million), and each address
  (an IPv6 /64 counts as one) has a few tries a second. A private room that must not be
  guessed wants tokens for one room each; their holders are told what is wrong.

## 4. Run it

On Linux with systemd, a unit of its own user:

```ini
[Service]
ExecStart=/usr/local/bin/frost relay
EnvironmentFile=/etc/frost/relay.env
User=frost-relay
Restart=on-failure
LimitNOFILE=20000
NoNewPrivileges=yes
ProtectSystem=strict
```

In a container: `docker run --env-file relay.env -v /etc/frost/relay.key:/etc/frost/relay.key:ro -p 7777:7777/udp -p 127.0.0.1:8080:8080 IMAGE frost relay`.

The relay writes JSON lines on standard output: `listening` with the key's fingerprint,
rooms made, players seated (with the token's `user`). No level has a key, a token or an
input.

(`LimitNOFILE`: each browser's connection is an open file; desktop programs share one.)

## 5. Open the port

UDP 7777 (or `FROST_RELAY_LISTEN`'s), in the machine's firewall and the provider's
rules: a project's `wss://HOST` sends desktop programs there. There is no dashboard.

### Browsers

A browser has no UDP, so it comes by WebSocket:

```sh
FROST_RELAY_WEB=127.0.0.1:8080
```

opens the relay's second port, off until it is named. A desktop program and a browser are
in one room with nothing more to set: a WebSocket message carries one datagram exactly as
UDP does, sealed as it is.

**TLS ends at a proxy in front of it**, which most hosts give you (a page that came by
`https:` may only open `wss:`). The relay speaks plain WebSocket on that port and has no
certificate. With Caddy, for example, the whole of it is

```
relay.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

`curl https://relay.example.com/` answers `200` and `a Coldwave relay`: give that address to
a host that wants a health check.

**Name the header with the browser's address.** Behind a proxy every connection comes from
the proxy, so all browsers would share one address's limits (`FROST_RELAY_RATE_ADDRESS`).
Say in which header your proxy writes the address it was reached from:

```sh
FROST_RELAY_WEB_HEADER=X-Forwarded-For
```

Off by default, because anyone who reaches the port directly could write that header and
be whoever they like: set it only when nothing but the proxy can reach the port
(`127.0.0.1`, or a private network). The last address in the header is the one read, the
one your own proxy added; a connection without the header is then refused.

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

## The connect token

What a game's own server signs and the relay checks when a player asks for a seat. In this
order, no padding, every number little-endian:

| Field | Bytes | What it holds |
| --- | --- | --- |
| version | 1 | `2` |
| expires | 8 | Unix time in seconds, unsigned. The relay refuses the token when its clock is past it |
| room | 6 | the room's code in ASCII, capitals (`K7MX2Q`), or six zero bytes: names no room |
| game, length | 1 | 1 to 128 |
| game | that many | `ID@VERSION` in UTF-8: the project's `id` and its `[export] version` (`0` where it has none), exactly as the player's game says it |
| user, length | 1 | 0 to 64 |
| user | that many | the player's lasting id, UTF-8 |
| owned, count | 1 | 0 to 128: how many items, not bytes |
| owned | 2 each | item numbers, 1 to 65535, each once, smallest first |
| tag | 32 | HMAC-SHA256 |

So a token is `50 + game + user + 2 * owned` bytes, 498 at most. The relay refuses one with
a byte left over, a length outside its limit, or items out of order or twice. As text it is
lowercase hex, two digits a byte, nothing before or after; the relay reads capitals too.

- **The HMAC** (RFC 2104 with SHA-256, not shortened) covers every byte before the tag,
  the version among them.
- **The key** is 32 bytes. `frost relay --token-key --out FILE` writes it as 64 hex digits;
  the HMAC's key is the 32 bytes they stand for, not the text. It is not the relay's own
  key. Whoever has it can sign tokens, so it stays on the server and in the relay. A token
  key written by 0.5.3 or before must be written again.

What the fields mean to the relay:

- **room**: six zero bytes let the player make a room, be put in any with a seat, and join
  one by its code. A code lets them into that room and nowhere else.
- **user**: free for the server to choose; the relay compares it and logs it, no more. It
  must be the same for one player every time, and every player in the room may be told it, so
  it may not be an email, a name, or an id that opens anything. A good one is the first 16
  bytes of an HMAC of the player's id under a secret of its own that never changes.
- **owned**: the relay does not know what an item is. A number once given to an item is
  never given to another.
- **expires**: looked at when the token arrives, not after: a player in a match stays in
  it. Ten minutes from now is enough. There is no grace, so both clocks must be right.

### From the page to the game

The page asks the game's server for the token and says it to the game; every player's script
then reads who each is and what is theirs, in the step the relay gave it, a late joiner's too:

```js
var token = await ask_my_server();         // the hex, or nothing when the shop is down
if (token) frost.say("token", token);
frost.say("play");
```

That is the page's own script, a file the project names (`[web] script = "page.js"`). With the
shop `frost add shop` writes, it is `shop/game.js`, whose `ask_my_server` is `shop.pass()`, and
`shop/README.md` ("A shop in the game itself") has the game's side: a tap that buys, and how to
play it all here.

```lua
for _, event in events("page") do
    if event.name == "play" then
        net.join(net.state().invited)           -- alone still: now the token is there
    elseif event.name == "token" then
        dress(event.player, event.said.owned)   -- { 1, 7, 300 }; event.said.user is who
    end
end
```

Say it before the game asks for its seat (`net.host()`, `net.join()`), which is why the game
waits for a word of the page's, and get a new one before each match, since it expires
(`frost.say("token", "")` plays the next without one). **The shop may be down, the game may not:** with
`FROST_RELAY_TOKENS=open` a player without a token plays with nothing owned. For something
bought in the middle of a match say a fresh token: it must be of the same game and `user` and
name this room or none, and every seat hears `"token"` again. One the relay does not take
costs the player nothing: the page's console says why (`E0585`).

### Tokens to hold a signer to

Three tokens to hold a signer to (the relay's own test holds these too):

**1. Nothing owned, no room** (102 bytes)

- key: `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f`
- expires: `1800000000`, room: none (six zero bytes)
- game: `com.example.duel@1.0`, user: `9f3c1a7be0d24458a6c1d0f2b7e95a13`, owned: `[]`

```
0200d2496b0000000000000000000014636f6d2e6578616d706c652e6475656c40312e302039663363316137626530643234343538613663316430663262376539356131330096b96a784d7af080085afdce59e063e2df14d5754e716748ff9a9cbfba4cb201
```

**2. Three items, one room** (108 bytes)

- key: `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f`
- expires: `1800000600`, room: `K7MX2Q`
- game: `com.example.duel@1.0`, user: `9f3c1a7be0d24458a6c1d0f2b7e95a13`, owned: `[1, 7, 300]`

```
0258d4496b000000004b374d58325114636f6d2e6578616d706c652e6475656c40312e3020396633633161376265306432343435386136633164306632623765393561313303010007002c01357ebfcf80ea97cd2ab1daa078c7ce60e692fed567e58d9da0c370d544b2a065
```

**3. An expiry past 32 bits, a letter of two bytes, the largest item** (66 bytes)

- key: `fff8f1eae3dcd5cec7c0b9b2aba49d968f88817a736c655e575049423b342d26`
- expires: `4294967301`, room: none (six zero bytes)
- game: `duel@0`, user: `Zoë`, owned: `[255, 256, 65535]`

```
020500000001000000000000000000066475656c4030045a6fc3ab03ff000001ffffdcdeba8407aa86a6fe048812bf73d9e5bba04484a63c5b550dde1e4a4d244308
```

In a server that has WebCrypto (Node, a worker, Deno):

```js
export async function connectToken(keyHex, { expires, room, game, user, owned }) {
  const text = new TextEncoder();
  const [g, u] = [text.encode(game), text.encode(user)];
  const items = [...new Set(owned)].sort((a, b) => a - b);
  if (!g.length || g.length > 128 || u.length > 64 || items.length > 128) throw new Error("too long for a token");
  if (items.some((n) => !Number.isInteger(n) || n < 1 || n > 65535)) throw new Error("an item number is 1 to 65535");
  const body = new Uint8Array(18 + g.length + u.length + 2 * items.length);
  const view = new DataView(body.buffer);
  body[0] = 2;
  view.setBigUint64(1, BigInt(expires), true);
  if (room) body.set(text.encode(room), 9);
  let at = 15;
  for (const bytes of [g, u]) { body[at] = bytes.length; body.set(bytes, at + 1); at += 1 + bytes.length; }
  body[at++] = items.length;
  for (const n of items) { view.setUint16(at, n, true); at += 2; }
  const raw = Uint8Array.from(keyHex.trim().match(/../g), (two) => parseInt(two, 16));
  const key = await crypto.subtle.importKey("raw", raw, { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const tag = new Uint8Array(await crypto.subtle.sign("HMAC", key, body));
  return [...body, ...tag].map((b) => b.toString(16).padStart(2, "0")).join("");
}
```

## Every setting

The settings file holds what a person sets; everything else keeps its default.

| Setting | Default | What it is for |
| --- | --- | --- |
| `FROST_RELAY_KEY_FILE` | none: **the relay refuses to start** | The relay's key: 64 hex digits, in a file only its owner reads |
| `FROST_RELAY_LISTEN` | `0.0.0.0:7777` | Where it is reached: one UDP port |
| `FROST_RELAY_WEB` | none | Where browsers reach it, by WebSocket: one TCP port, behind a proxy with TLS |
| `FROST_RELAY_WEB_HEADER` | none | The header that proxy names a browser's address in; believed only when set |
| `FROST_RELAY_TOKENS` | `required` | Who gets in: holders of a connect token, or (`open`) anyone with the game |
| `FROST_RELAY_GAMES` | none | `id@version` patterns between commas (`com.example.duel@1.*`); `open` needs it |
| `FROST_RELAY_KEY_OLD_FILE` | none | The key before, while games still pin it |
| `FROST_RELAY_MAX_ROOMS` | 1,000 | Memory and CPU: a room past it is refused in words |
| `FROST_RELAY_RATE_CLIENT` | `300,200000` | Datagrams and bytes a second one player may send; more are dropped and counted |
| `FROST_RELAY_RATE_ADDRESS` | `10,6,16` | One address's first datagrams in 10 s, rooms a minute, and players (16: players behind one router) |
| `FROST_RELAY_IDLE_S` | 60 | Seconds after which a player or room not heard from is let go |
| `FROST_RELAY_LOG` | `info` | `error`, `warn`, `info` or `debug` (`debug` has addresses) |

Should the relay fail on something a player sent, that player's room closes and every other
plays on: its players are told so (`E0549`), and the log has a line at `error` with the
room's code (`"event":"failed"`), after the line that says where. Send us that one.

A room has 2 to 16 players, the engine's most; what sixteen cost a player's line and machine is
measured in `docs/multiplayer.md`, "More than eight". Recording matches to disk is not built yet.
