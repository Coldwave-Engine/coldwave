# The shop in a real browser

This harness requires an installed Wrangler and Chrome and runs separately from `node --test`. Keep the sample hat and coat in the catalogue. Use three terminals in this folder and start them in this order.

1. Run `node stripe.mjs`. It copies the current browser module into the ignored asset folder, creates disposable secrets and serves fake payments on loopback.
2. On a fresh local D1 database run `wrangler d1 execute shop --local --file=../server/schema.sql` once. Then run `wrangler dev --local --port 8791`.
3. Run `node flow.mjs`. Set `CHROME` to the Chrome executable if it differs from the macOS default. The script starts a fresh profile and uses a virtual authenticator. It exits unsuccessfully on a failed assertion.

The harness exercises renewal using an adjustable Worker clock, a failed checkout followed by a day of elapsed time, packed registration with extension data, real discoverable login, software-signed assertion extensions, refunds and deletion. It checks the browser's token using Node's HMAC, verifies its expiry against the adjustable clock and checks the hat's number before and after the refund. It uses no production credentials. Never deploy this harness. Stop both servers after the run. The ignored Chrome profiles and local D1 state can be discarded.
