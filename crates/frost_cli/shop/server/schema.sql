PRAGMA foreign_keys = ON;
CREATE TABLE players (
  id TEXT PRIMARY KEY, recovery TEXT UNIQUE
);
CREATE TABLE sessions (
  hash TEXT PRIMARY KEY, player TEXT NOT NULL REFERENCES players ON DELETE CASCADE, expires INTEGER NOT NULL,
  temporary INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX sessions_by_player ON sessions(player);
CREATE TABLE challenges (
  session TEXT PRIMARY KEY REFERENCES sessions ON DELETE CASCADE,
  value TEXT NOT NULL, kind TEXT NOT NULL, expires INTEGER NOT NULL
);
CREATE TABLE credentials (
  id TEXT PRIMARY KEY, player TEXT NOT NULL REFERENCES players ON DELETE CASCADE,
  public TEXT NOT NULL, counter INTEGER NOT NULL, warning INTEGER
);
-- Fail a whole batch if the preceding conditional write lost a race.
CREATE TABLE guards (ok INTEGER CHECK(ok=1));
CREATE TRIGGER clear_guard AFTER INSERT ON guards BEGIN DELETE FROM guards; END;

CREATE TABLE orders (
  id TEXT PRIMARY KEY, player TEXT REFERENCES players ON DELETE SET NULL, item TEXT NOT NULL,
  price INTEGER NOT NULL, currency TEXT NOT NULL, live INTEGER NOT NULL, created INTEGER NOT NULL,
  checked INTEGER DEFAULT 0, checkout TEXT, session TEXT UNIQUE, intent TEXT UNIQUE, paid INTEGER DEFAULT 0, failed INTEGER DEFAULT 0,
  state TEXT NOT NULL DEFAULT 'open', revoked INTEGER DEFAULT 0, review TEXT, received INTEGER
);
CREATE INDEX player_orders ON orders(player,item,state);
CREATE INDEX pending ON orders(state,live,checked,created);
CREATE TABLE grants (
  player TEXT REFERENCES players ON DELETE CASCADE, item TEXT, PRIMARY KEY(player,item)
);
CREATE VIEW owned AS
  SELECT player,item FROM orders WHERE state='paid' AND revoked=0 AND player IS NOT NULL
  UNION SELECT player,item FROM grants;

CREATE TABLE item_numbers (item TEXT PRIMARY KEY, number INTEGER NOT NULL UNIQUE CHECK(number BETWEEN 1 AND 65535));
CREATE TABLE decisions (
  order_id TEXT PRIMARY KEY REFERENCES orders(id), decision TEXT NOT NULL CHECK(decision IN ('give','close')),
  decided INTEGER NOT NULL
);
CREATE TABLE events (id TEXT PRIMARY KEY);
CREATE TABLE refunds (id TEXT, live INTEGER, intent TEXT NOT NULL, amount INTEGER NOT NULL, rank INTEGER NOT NULL, PRIMARY KEY(id,live));
CREATE INDEX refunds_by_payment ON refunds(intent,rank);
CREATE TABLE disputes (id TEXT, live INTEGER, intent TEXT NOT NULL, outcome TEXT NOT NULL, PRIMARY KEY(id,live));
CREATE INDEX disputes_by_payment ON disputes(intent,outcome);
CREATE VIEW outcomes AS SELECT *, CASE
  WHEN EXISTS(SELECT 1 FROM decisions WHERE order_id=orders.id AND decision='close') THEN 'closed'
  WHEN EXISTS(SELECT 1 FROM disputes WHERE live=orders.live AND intent=orders.intent AND outcome='lost') THEN 'lost'
  WHEN (SELECT sum(amount) FROM refunds WHERE live=orders.live AND intent=orders.intent AND rank=1)>=coalesce(received,price) THEN 'refunded'
  WHEN paid=0 AND review IS NOT NULL THEN 'review'
  WHEN paid=0 THEN CASE WHEN failed THEN 'failed' ELSE 'open' END
  WHEN EXISTS(SELECT 1 FROM disputes WHERE live=orders.live AND intent=orders.intent AND outcome='open') THEN 'disputed'
  ELSE 'paid' END AS next FROM orders;

CREATE TABLE outbox (
  id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, player TEXT NOT NULL, item TEXT,
  created INTEGER NOT NULL, due INTEGER NOT NULL, attempts INTEGER DEFAULT 0, dead INTEGER DEFAULT 0
);
CREATE INDEX ready ON outbox(dead,due);
