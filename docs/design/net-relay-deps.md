# The relay's cryptography: the dependency case

Status: decided 19 Dec 2026. The maintainers took `chacha20poly1305` and `x25519-dalek`
as proposed, and `blake3` (with its `pure` feature) in place of `blake2`; all three
live in `frost_remote` behind the `relay` feature only, with their lines in `DEPS.md`.
Step 3 of `docs/design/net-relay.md` is built on them (`crates/frost_remote/src/net/relay/secure.rs`).

## What is needed, and why we do not write it

Section 4 of the design: every packet between a client and the relay encrypted and
authenticated (an AEAD), a key exchange so that a game pins the relay's public key and
needs no backend (X25519), and a keyed hash for connect tokens, the challenge cookie
and key fingerprints. Cryptography is never ours: these are the three crates we would
take, each from the RustCrypto or dalek projects, pure Rust, no C.

Step 2 made its challenge cookie with the standard library's `RandomState` (SipHash-1-3
with random keys): enough to keep a loopback relay from answering a forged address, not
a MAC to sign a token with. That is the third crate's job, and now `blake3`'s.

## The three crates, as proposed

The third column is the proposal's `blake2`; `blake3`, as chosen, is measured below.

Measured 19 Dec 2026 on one Apple M4 Max, in a scratch crate outside the repository
(deleted after), `cargo build --release` from an empty target folder with the sources
already fetched, at a 1-minute load of 10 to 11. "Added" is against the same program
without the crate (436 KB). Build times at that load are rough; an earlier run at a load
of 45 took 28 s, 43 s and 13 s for the older major versions.

| | AEAD | Key exchange | Hash / MAC |
| --- | --- | --- | --- |
| Crate | `chacha20poly1305` 0.11.0 (RustCrypto) | `x25519-dalek` 3.0.0 (dalek) | `blake2` 0.11.0 (RustCrypto), keyed BLAKE2s as the MAC |
| Released | 28 Jun 2026 | 6 Jul 2026 | 26 Aug 2026 |
| Licence | Apache-2.0 OR MIT | BSD-3-Clause | MIT OR Apache-2.0 |
| Features | `default-features = false, features = ["alloc"]` | `default-features = false, features = ["static_secrets", "zeroize"]` | `default-features = false` |
| Clean build | 3.5 s | 2.4 s | 1.7 s |
| Added to a release binary | 21 KB | 23 KB | 19 KB |
| Pulls in | `aead`, `chacha20`, `poly1305`, `cipher`, `universal-hash`, `inout`, `crypto-common`, `hybrid-array`, `block-buffer`, `ctutils`, `cmov`, `typenum`; `cfg-if` (already ours) | `curve25519-dalek` 5.1.0, `subtle`, `zeroize`, `rand_core`; `cfg-if` | `digest`, `block-buffer`, `crypto-common`, `hybrid-array`, `ctutils`, `cmov`, `typenum` |
| Already in our `Cargo.lock` | `cfg-if` only | `cfg-if` only | none |
| C | none (no `build.rs` compiles any) | none (`curve25519-dalek`'s `build.rs` only picks a backend) | none |
| `unsafe` inside | yes: `chacha20` (66 lines) and `poly1305` (50) in their SIMD backends, `cmov` (28) for constant-time selects, `hybrid-array` (43) | yes: `curve25519-dalek` (38) in its SIMD backends, `zeroize` (21), `subtle` (2) | yes: `hybrid-array`, `cmov`; `blake2` itself 1 |

The `unsafe` is in the dependencies, as in every cryptography crate that is fast and
constant-time; none is ours, and the workspace's `unsafe_code = "forbid"` still holds
for our crates. All three share RustCrypto's `hybrid-array`, `typenum`,
`crypto-common`, `cmov` and `ctutils`, so taken together they add at most the sum of
the rows (63 KB, 7.6 s of clean build here) and about 20 crates, fewer where they share
(not measured together). Every one is
pure Rust, so it builds for the web and for consoles as the rest does.

## Alternatives weighed

- **`ring`** or **`aws-lc-rs`**: one crate for all three, but C and assembly built by
  `cc`: against "pure Rust or portable C/C++" for consoles, and a build that needs a C
  compiler for every target.
- **`snow`** (Noise protocol): a whole handshake, built on the same RustCrypto crates;
  more than the netcode-style handshake the design needs, and its own framing.
- **`sha2` + `hmac`** in place of `blake2`: the same family and cost; BLAKE2s is a MAC
  with a key by itself, one crate where HMAC-SHA-256 is two.
- **`blake3`**: faster on long inputs, but carries C and assembly by default
  (`pure` feature to avoid it); our inputs are tokens of under 200 bytes.

## `blake3`, as chosen

Measured 19 Dec 2026 the same way, at a load of about 20: `blake3` 1.8.9 (released 1 Dec
2026), licence CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception,
`default-features = false, features = ["pure"]`: a clean build 2.3 s, 24 KB added to the
release binary. It pulls in `arrayvec` and `cfg-if` (already ours) and
`constant_time_eq` (CC0-1.0 OR MIT-0 OR Apache-2.0, new); `cc` (ours) is its build
dependency, run only without `pure`. With `pure` no C or assembly is built. The relay
uses three of its calls: `derive_key` (every key from the one secret), `keyed_hash`
(tokens, the cookie) and `Hasher::new_derive_key` with `finalize_xof` (a connection's
two keys).

## Decided

1. These three, `blake3` in place of `blake2`.
2. In `frost_remote` behind the `relay` feature only: a game with no relay never builds
   them.
3. Step 3 is built: the handshake, tokens, every packet sealed (`net-relay.md`).
