# Shop

`frost add shop` wrote this folder: accounts by passkey, a shop paid through Stripe, and hooks. `shop.toml`, `wrangler.toml`, `game.js` and what you put beside them are the game's. `server/`, `page.js`, `tool.mjs`, `local.mjs`, `test/` and this page are the engine's: a newer engine's `frost add shop` writes them again, so do not change them.

One Worker, one D1 database, one game origin. Only cosmetics. The game draws the shop and decides when to offer account recovery. No packages, build, passwords, contact details or server-side nicknames.

## Five minutes on this computer

Use Node 24 or newer. From the directory containing `shop/`, run

```sh
node --test
node shop/local.mjs
```

Open `http://localhost:8787/` in a browser that accepts secure cookies on localhost. In its console try `await shop.me()`, then `await shop.buy('hat')`. After navigation, check that `await shop.me()` includes the hat and `atRisk: true`. Try `await shop.keep()` from a user gesture or `await shop.keep(true)` for a recovery code alone. Save the returned `recovery` privately. Try `await shop.recover(code)` in another browser and save the replacement.

To play the exported game with it, name its folder, and give it the key your local relay reads passes with. Use `PORT` for another port.

```sh
frost export web game.toml --out web
frost relay --config relay.env --token-key --out token.key
TOKEN_KEY=$(cat token.key) node shop/local.mjs web
```

The loopback preview uses the catalogue, a fresh in-memory SQLite database, disposable keys and an automatic simulated payment. It never contacts Stripe or a hook receiver. Restart to reset. Never deploy the preview or serve the project directory. The tests need no listener. They use WebCrypto, an independent event signer and SQLite transactions behind a D1 adapter.

## Put it in the game

`page.js` is a module, exported with the game when its page's script imports it ([the whole path](#a-shop-in-the-game-itself)). Route `/shop/api/*` on this same origin to the Worker. It also recognizes bare paths such as `/me` if routed directly. Call `me()` on game startup **and at the site root** so Checkout can return there. Preserve the query on that route.

```js
import { shop } from './page.js'

async function refresh() {
  const result = await shop.me()
  if (result.code) return showProblem(result.code)
  draw(result.player, result.items, result.kept, result.passkeys)
  if (result.atRisk) offerKeep()
}
shop.addEventListener('change', refresh)
await refresh()
```

All calls return promises. Except for `pass()`, handle a short `code` on failure, including `cancelled`, `no_passkeys`, `popup`, `owned`, `processing`, `limit` and `unavailable`. API presence is only a capability hint. A specific authenticator can still refuse.

| Call | What the game should do |
| --- | --- |
| `me()` | A first visit returns `player: null` and writes nothing. Offer Keep when `atRisk` is true. |
| `keep()` | Add a discoverable passkey. On first keep show `recovery` once. Call again to add another passkey. |
| `keep(true)` | Offer a first recovery code without a passkey. |
| `back()` | Use a discoverable passkey. Only a guest merges. Switching from an already kept account leaves it intact. |
| `recover(code)` | Use the code once, invalidate existing sessions and show the replacement. Existing passkeys remain valid. |
| `buy(id)` | Run on a click. The tab goes to hosted Checkout. A frame opens a new tab synchronously. |
| `pass()` | If the result is `null`, join immediately as a guest. Leave cosmetics unused until the next match. |
| `mine()` | Export linked records as JSON. Treat the export as private. |
| `leave()` | Ask for confirmation in the game first. Deletion is immediate. |

The first purchase or account action establishes a guest. The page uses `POST /start` before checkout and reports `cookies` if a second request loses the session. A session created only to start a passkey login expires in two days without renewal. Buying or keeping promotes it to the normal 400-day lifetime, renewed at most daily. Browsers can drop cookies earlier. Clearing the cookie can strand guest purchases. The sweep removes expired sessions and unkept players with no sessions, orders or grants.

Set `title` in `shop.toml` for the device's passkey picker. The verifier requires user verification and ES256 on the exact site hostname. Registration requests `none`. The server trusts no attestation statement and reads the key from authenticator data. Extensions must form exactly one CBOR map when flagged. A non-increasing counter when either value is nonzero records a warning and blocks that assertion. After deletion the page signals each removed credential to browsers that support it.

Recovery codes have 26 random base32 characters (130 bits), grouped by five with one final character. The alphabet omits I, L, O and U. Case, spaces and dashes are ignored. Previously issued 32-character codes still require their exact original spelling and rotate to the new format after use.

## A shop in the game itself

The game draws the hat and hears what is owned. The page buys and signs. They talk by `page.say` and `events("page")` in the game, `frost.on` and `frost.say` in the page. The page's side is `game.js`, which `frost add shop` named in the project file (`[web] script = "shop/game.js"`), so every export has it with `page.js`. A game whose page has a script of its own imports it there: `import './shop/game.js'`. The game's side:

```lua
function step()
    for _, event in events("page") do
        if event.name == "play" then
            net.join(net.state().invited)                 -- the pass is there, or there is none
        elseif event.name == "token" then
            dress(event.player, event.said.owned)         -- { 1, 3 }: the items' numbers
        end
    end
    for player = 0, 1 do                                  -- each player of the game
        if input.just_pressed("buy", player) then
            page.say("buy", { item = "hat" }, { player = player })
        end
    end
end
```

- `{ player = player }` says it to that player's page alone. Without it every page in the match would open Checkout.
- The game waits for `play` before `net.join`, because a seat is asked for with the pass that is there then.
- Only the relay says `token` to the game, after it checked the pass. Never dress a player by any other word of a page.
- Every seat hears it, a late joiner too, and once more when a fresh pass comes in the match.
- `await hand()` again before the next match of the same page: a pass lasts ten minutes.

## Relay connect tokens

Set `game` in `shop.toml` to the project ID known to the relay, and `version` to the export version or `"0"`. The Worker always supplies the ID. Call `await shop.pass()` after `me()`, or `shop.pass(runningVersion)` when the running export differs from the deployment. The page remembers the first version returned by `me()`. Versions are printable, at most 64 UTF-8 bytes, without `@`. The full `ID@VERSION` must fit in 128 bytes. An optional second argument restricts admission to one six-character uppercase alphanumeric room. Omitting it leaves the room unrestricted.

The result is a lowercase hex version 2 token valid for ten minutes. The relay checks it at admission. Keep both clocks accurate. A known anonymous visitor gets `null` immediately. A direct `POST /pass` cannot create a guest. An unkept guest with a session can use their items. The page renews on demand within 30 seconds of expiry and clears the cache on account and inventory changes. Call `me()` before joining to pick up refunds. On timeout (two seconds) or failure, pass no token and use an open relay (`FROST_RELAY_TOKENS=open`) for guest play. An issued token can still be presented until it expires. A match already in progress is unaffected.

Every seat sees the lasting ID. It is the first 16 bytes of HMAC-SHA256 with the independent `USER_KEY` over the UTF-8 text of the database player ID, written as 32 lowercase hex digits. It cannot authenticate to the shop. **Keep USER_KEY stable and backed up.** Changing it gives every player a different relay identity. Prior relay history will no longer match, and an in-match refresh using the new identity will fail. Shop accounts and inventory stay intact.

Give each item a permanent, unique integer `number` from 1 through 65535. D1 records the catalogue on sale, grant or token issuance and retains retired mappings. Never change an ID's number or reassign a retired number. Preserve the mapping across restores and deployments. An inventory with an unknown mapping or more than 128 distinct items cannot be signed. The page falls back to guest play.

The browser remembers the full previous same-origin URL in tab storage. The success query causes a server-side Stripe lookup. Cancellation just returns. Never award anything from the query. A blocked popup, partitioned cookies or storage, or a restrictive iframe sandbox may require playing on the top-level site. Cross-origin WebAuthn is refused. The `change` event covers local changes and same-partition tabs with BroadcastChannel. Refresh on focus for later webhook changes.

## Deploy in test mode, then go live

The owner steps require control of the site, provider accounts or secrets. Deployment uses the owner's existing Wrangler CLI. The runtime has no Wrangler dependency.

1. **Owner** — Choose the HTTPS game origin, control its routing and choose the seller. Confirm Stripe account eligibility, product classification, tax treatment, refund terms and supported API version. With `seller = "stripe"` (default), Checkout requests Managed Payments. Confirm Stripe handles sales, tax, receipts and disputes under your agreement. With `"me"` the flag is omitted and the owner handles those responsibilities.
2. Set `origin` in `shop.toml` to the canonical origin without a trailing slash. Leave `live = false`. Use the shown TOML subset with one setting per line, double-quoted JSON-compatible strings, positive integers, booleans and whole-line comments. Put optional HTTPS hooks before item tables. Use stable IDs, lowercase currency, integer minor units, inclusive prices and real public HTTPS pictures. Replace all placeholder pictures and verify the example tax codes. Redeploy after edits.
3. **Owner** — Authenticate Wrangler, choose a unique Worker and database name, and run `cd shop` then `wrangler d1 create shop` (adjust the name consistently). Copy the returned database ID into `wrangler.toml`. Reserve both rate-limit namespaces for this deployment. Run `wrangler d1 execute shop --remote --file=server/schema.sql` once on the empty database.
4. **Owner** — In the Stripe test dashboard create a snapshot webhook destination at your origin plus `/shop/api/webhook`. Use the version in `server/stripe.js` and select all nine types below. Get its signing secret. Prefer a restricted key with only **Checkout Sessions — Write** for creating and retrieving sessions. Both restricted and standard keys must match the configured mode.
5. **Owner** — In `shop/`, use the commands below. Enter each secret through its prompt. Use independent random values of at least 32 bytes for the receiver and admin secrets. Keep them in a secret manager. Give only the receiver secret to your receiver. Use two different 32-byte random secrets, each encoded as 64 hex digits, for `TOKEN_KEY` and `USER_KEY`. The Worker decodes both to raw bytes and refuses malformed or equal keys. Share only `TOKEN_KEY` with the relay as its token verification key. Rotate that key on both sides together. Previously issued tokens will fail verification after rotation. No secret belongs in source, command arguments, a client bundle or a file.

```sh
wrangler secret put STRIPE_KEY
wrangler secret put STRIPE_HOOK_SECRET
wrangler secret put HOOK_SECRET
wrangler secret put ADMIN_KEY
wrangler secret put TOKEN_KEY
wrangler secret put USER_KEY
```

6. **Owner** — Deploy with `wrangler deploy`. Attach the same-origin `/shop/api/*` route in the Worker dashboard. Serve the exported game from the same origin, and nothing else of `shop/`. Check the minute cron and D1 binding. Disable request body, cookie and authorization logging at proxies and in observability tools.
7. Test a real browser registration and return, repeat taps, Stripe test checkout, refund, webhook replay, delivery failure, cron recovery, the guest fallback and account deletion before taking money. Check that the selected Stripe version, Managed Payments fields and inclusive totals work with this account. Confirm that D1 rolls back the full batch on a failed conditional write.
8. **Owner** — Repeat with a separate empty production database, production origin, live webhook destination and fresh secrets. Set `live = true` and use the matching live API key. Never reuse test data for production. The Worker refuses mismatched key modes and live localhost configurations. Deploy, verify the route, then enable buying in the game.

### Stripe sandbox checks still required

These checks require the owner's Stripe sandbox. The local mock cannot establish the answers.

1. Create a Managed Payments checkout with inline `price_data`, a product tax code and inclusive tax. Verify Stripe accepts the combination and that the charged total matches the order.
2. Checkout requests `adaptive_pricing[enabled]=false`. Check acceptance for both seller modes and try a buyer who normally sees a different currency. Compare the session's amount and currency, presentment fields, and the amounts and currencies of partial and full refunds. A different unit can cause a payment to need review or an incorrect refund comparison. Keep buying disabled until the units agree.
3. Check that the **webhook destination** and API requests both use `2026-12-16.endive`. Inspect delivered snapshot events for the IDs and fields used here.
4. Trigger a refund handled by Stripe itself. Verify which creation, update, failure or dispute events arrive, their payment intent linkage, and that replay leaves the inventory correct.

## Payment and hook rules

Subscribe to `checkout.session.completed`, `checkout.session.async_payment_succeeded`, `checkout.session.async_payment_failed`, `checkout.session.expired`, `refund.created`, `refund.updated`, `refund.failed`, `charge.dispute.created` and `charge.dispute.closed`.

An order freezes its price and creation form. A retry reuses that order and idempotency key. A paid session must match the saved session ID, references, mode, amount and currency. The webhook records its event ID in the effect transaction. Unrelated or unknown events are ignored. Only minimal identifiers, amounts and state are retained. The API never saves or logs raw payment objects, card details, billing names, addresses or contact information.

Ownership is the union of active orders and manual grants. Merging preserves both orders even when they represent the same item. A refund affects just its source order. Successful partial refunds add up. A failed or canceled refund beats an older success. A closed dispute beats an open one. Loss, full refund and open dispute each block that order, in that priority order. A win or failed refund clears only its own block. The test visits every permutation of five events and checks that every possible repeat at each prefix writes nothing.

The minute cron claims up to 30 open orders, starting one hour after creation and at most hourly thereafter, and up to 20 due hooks. Monitor backlogs and Worker limits. A lost checkout webhook can be recovered from Stripe. A missing refund, dispute or async failure event may need replay from Stripe. An order still lacking a session after 23 hours fails automatically. A new tap can purchase again. An expired Stripe checkout is replaced within the same call. A late paid event for an abandoned order goes to review.

Hooks are at least once and can arrive out of order. `bought` and `returned` track a paid order becoming active or inactive, including reversals. Manual grants do not emit payment events. `kept` fires on first keep and `left` on deletion. The current configured HTTPS destination receives JSON with `id, kind, player, item, created` (milliseconds). Verify `Shop-Signature` over the unmodified bytes using HMAC-SHA256 with `HOOK_SECRET`, signing decimal Unix seconds, a dot and the body. Check `t` within five minutes and compare the hex `v1` in constant time. Deduplicate by delivery ID and reply 2xx. No redirects. Timeout is five seconds. Retry pauses double from one minute to six hours. At three days, or if the URL was removed, the row becomes dead.

## Operations

Run `node shop/tool.mjs trouble` for the newest 100 mismatches and duplicate active purchases. A mismatch blocks another purchase while under review. The Worker records the payment intent when available and unclaimed. A full refund of the actual charged amount or a lost dispute then releases the item for purchase automatically. A failed refund can reopen the review.

**Owner** — Compare order, session and intent with Stripe. For a reviewed order use `node shop/tool.mjs settle ORDER give` to authorize the item or `node shop/tool.mjs settle ORDER close` to end the order without granting it. Closing allows a new purchase unless another source already grants the item. These decisions are final and recorded with a Unix-millisecond timestamp in `sales`. Neither command moves money. A later refund or dispute still applies to an authorized payment with a linked intent. Resolve duplicate charges in Stripe.

From the parent directory, inject `ADMIN_KEY` into the tool environment from your secret manager. Use `node shop/tool.mjs sales`, `items PLAYER`, `grant PLAYER ITEM`, `take PLAYER ITEM` or `dead` with that same command prefix. Sales and dead hooks show the latest 100. Taking removes a grant and suppresses existing paid sources. Granting creates an independent override. **Owner** — Make financial refunds in Stripe. The webhook updates the item.

Leaving deletes the player, recovery hash, sessions, challenges, passkeys and grants. Orders keep accounting records with the player ID set to null. Late events still update the books. A pending or dead delivery can retain the former random player ID. Delivered rows are removed. Review dead rows and receiver retention separately. The game must remove any nickname it stores.

The optional address and session bindings allow 1,200 and 60 requests per minute respectively. The signed, size-limited webhook bypasses both. Without bindings there is no distributed throttle. Server fault logs contain the recognized route, code, error class and source location only. JSON bodies are capped at 24 KiB and signed Stripe bodies at 64 KiB. Protect the game against script injection. Same-origin scripts can act as the current player. This small implementation has no push service, automatic financial reconciliation of closed orders or independent security audit.
