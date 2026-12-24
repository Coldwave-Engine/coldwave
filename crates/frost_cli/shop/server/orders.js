import { b64, check, guard, report, shape } from './core.js'
import { registerItems } from './tokens.js'
import { checkout, stripe } from './stripe.js'
import { authenticate, transitions } from './hooks.js'

const abandoned = 23*3600000
function expire(c) {
  return c.q(`UPDATE orders SET failed=1,state='failed',checkout=NULL
    WHERE state='open' AND live=? AND session IS NULL AND created<=?`,Number(c.config.live),c.now()-abandoned)
}

/** @param {import('./core.js').Context} c @param {import('./core.js').Player} a @param {{item:string}} body */
export async function buy(c, a, body) {
  await registerItems(c)
  const item = c.config.items.find(i => i.id === body.item)
  for (let attempt=0; attempt<2; attempt++) {
    const order = await reserve(c,a,item)
    const s = await stripe(c,order)
    if (s.status === 'open' && s.payment_status !== 'paid') {
      check(typeof s.url === 'string' && s.url.startsWith('https://checkout.stripe.com/'),'stripe',502)
      return {order:order.id,url:s.url}
    }
    await settle(c,order,s)
    if (s.status !== 'expired') check(false,'processing',409)
  }
  check(false,'stripe',502)
}

async function reserve(c,a,item) {
  const id = b64(c.random(16)), live = Number(c.config.live), now = c.now()
  const [,,rows] = await c.db.batch([expire(c),
    c.q(`INSERT INTO orders(id,player,item,price,currency,live,created,checked,checkout)
      SELECT ?,?,?,?,?,?,?,?,? WHERE NOT EXISTS(SELECT 1 FROM owned WHERE player=? AND item=?)
      AND NOT EXISTS(SELECT 1 FROM orders WHERE player=? AND item=? AND live=? AND state IN ('open','review'))`,
      id,a.id,item.id,item.price,item.currency,live,now,now,checkout(c,item,id),a.id,item.id,a.id,item.id,live),
    c.q(`SELECT * FROM orders WHERE player=? AND item=? AND live=? AND state IN ('open','review')
      AND NOT EXISTS(SELECT 1 FROM owned WHERE player=? AND item=?) ORDER BY created LIMIT 1`,
      a.id,item.id,live,a.id,item.id)
  ])
  const order = rows.results[0]
  check(order,'owned',409)
  check(order.state !== 'review','review',409)
  return order
}

// Payment and owner decisions select by order ID. Adjustments know only the intent.
async function commit(c, event, writes, intent, orderId) {
  if (event) writes.unshift(c.q('INSERT INTO events VALUES(?)',event))
  const field = orderId ? 'id' : 'intent', value = orderId || intent
  if (value) writes.push(...transitions(c,field,value),
    c.q(`UPDATE orders SET state=(SELECT next FROM outcomes WHERE ${field}=?)
      WHERE ${field}=? AND live=?`,value,value,Number(c.config.live)))
  try { await c.db.batch(writes) }
  catch (error) {
    if (!event || !await c.q('SELECT id FROM events WHERE id=?',event).first()) throw error
  }
}

/** All paid paths use the same session checks and atomic state transition. */
/** @param {import('./core.js').Context} c @param {import('./core.js').Order} order @param {object} s @param {string} [event] */
export async function settle(c, order, s, event, failed = false) {
  check(order && s.livemode === !!order.live && s.livemode === c.config.live,'session')
  const paid = s.payment_status === 'paid', intent = s.payment_intent
  const matches = order.session && s.id === order.session && s.client_reference_id === order.id &&
    s.metadata?.order === order.id
  const reason = !matches ? 'session' : s.amount_total !== order.price ? 'amount' :
    s.currency !== order.currency ? 'currency' :
    !intent || typeof intent !== 'string' || (order.intent && intent !== order.intent) ? 'intent' : null
  if (paid) {
    const received = Number.isSafeInteger(s.amount_total) && s.amount_total>0 ? s.amount_total : null
    const ref = typeof intent === 'string' && intent ? intent : null
    // A conflicting intent stays with its original order. Never let a replay undo an owner decision.
    const writes = [c.q(`UPDATE orders SET
      intent=coalesce(intent,(SELECT ? WHERE NOT EXISTS(SELECT 1 FROM orders WHERE intent=?))),
      received=CASE WHEN paid THEN received ELSE coalesce(received,?) END,
      review=coalesce(review,?) WHERE id=? AND NOT EXISTS(SELECT 1 FROM decisions WHERE order_id=orders.id)`,
      ref,ref,received,reason || 'intent',order.id)]
    if (!reason) writes.push(c.q(`UPDATE orders SET paid=1,failed=0,review=NULL,received=price
      WHERE id=? AND intent=? AND NOT EXISTS(SELECT 1 FROM decisions WHERE order_id=orders.id)`,order.id,intent))
    return commit(c,event,writes,null,order.id)
  }
  check(matches,'session')
  const writes = []
  if (failed || s.status === 'expired') writes.push(
    c.q("UPDATE orders SET failed=1,state='failed' WHERE id=? AND paid=0 AND state='open'",order.id))
  if (event || writes.length) await commit(c,event,writes)
}

export async function reconcile(c, a, body) {
  shape(body,['order'])
  const order = await c.q('SELECT * FROM orders WHERE id=? AND player=? AND live=?',
    body.order,a.id,Number(c.config.live)).first()
  check(order && order.session,'order')
  await settle(c,order,await stripe(c,order))
  return { ok:true }
}

const sessions = ['completed','async_payment_succeeded','async_payment_failed','expired'].map(t => 'checkout.session.'+t)
const refunds = ['refund.created','refund.updated','refund.failed']
const disputes = ['charge.dispute.created','charge.dispute.closed']
export async function webhook(c, header, raw) {
  const envelope = await authenticate(c,header,raw)
  check(envelope?.constructor === Object)
  const {id,type,livemode,data} = envelope
  if (livemode !== c.config.live || ![...sessions,...refunds,...disputes].includes(type)) return
  const s = data?.object
  check(s?.constructor === Object)
  check(typeof id === 'string' && id && typeof s.id === 'string' && s.id)
  if (await c.q('SELECT id FROM events WHERE id=?',id).first()) return
  if (sessions.includes(type)) {
    if (s.livemode !== livemode) return
    const order = await c.q(`SELECT * FROM orders WHERE live=? AND (session=? OR id=? OR id=?)
      ORDER BY session=? DESC LIMIT 1`,Number(livemode),s.id,s.client_reference_id ?? null,s.metadata?.order ?? null,s.id).first()
    if (!order) return
    if (!order.session) {
      check(order.state !== 'open' || c.now()-order.created >= abandoned,'retry',503)
      if (s.payment_status !== 'paid') return commit(c,id,[expire(c)])
    }
    return settle(c,order,s,id,type === sessions[2] || type === sessions[3])
  }
  const intent = s.payment_intent
  if (!intent || (s.livemode !== undefined && s.livemode !== livemode)) return
  check(typeof intent === 'string')
  // An adjustment can arrive before we know which order its intent belongs to.
  if (refunds.includes(type)) {
    check(Number.isSafeInteger(s.amount) && s.amount > 0)
    const rank = type === 'refund.failed' || ['failed','canceled'].includes(s.status) ? 2 : Number(s.status === 'succeeded')
    await commit(c,id,[c.q(`INSERT INTO refunds VALUES(?,?,?,?,?) ON CONFLICT(id,live)
      DO UPDATE SET rank=max(rank,excluded.rank)`,s.id,Number(livemode),intent,s.amount,rank)],intent)
  } else {
    const outcome = type === disputes[0] ? 'open' : s.status === 'lost' ? 'lost' :
      ['won','warning_closed'].includes(s.status) ? 'won' : 'open'
    await commit(c,id,[c.q(`INSERT INTO disputes VALUES(?,?,?,?) ON CONFLICT(id,live)
      DO UPDATE SET outcome=excluded.outcome WHERE outcome='open'`,s.id,Number(livemode),intent,outcome)],intent)
  }
}

export async function sweep(c) {
  await expire(c).run()
  const rows = await c.q(`SELECT * FROM orders WHERE state='open' AND live=?
    AND checked<=? ORDER BY checked,created LIMIT 30`,Number(c.config.live),c.now()-3600000).all()
  for (const order of rows.results) {
    const claim = await c.q(`UPDATE orders SET checked=? WHERE id=? AND checked=? AND state='open'
      RETURNING id`,c.now(),order.id,order.checked).first()
    if (!claim) continue
    try { await settle(c,order,await stripe(c,order)) }
    catch (error) { report('sweep',error) }
  }
  await c.db.batch([
    c.q('DELETE FROM sessions WHERE expires<=?',c.now()),
    c.q('DELETE FROM challenges WHERE expires<=?',c.now()),
    c.q(`DELETE FROM players WHERE recovery IS NULL
      AND NOT EXISTS(SELECT 1 FROM sessions WHERE player=players.id)
      AND NOT EXISTS(SELECT 1 FROM orders WHERE player=players.id)
      AND NOT EXISTS(SELECT 1 FROM grants WHERE player=players.id)`)
  ])
}

export async function admin(c, body) {
  const {action,player,item} = body
  if (action === 'settle') {
    shape(body,['action','order','decision'])
    const {order,decision} = body
    check(['give','close'].includes(decision))
    try {
      await commit(c,null,[
        c.q(`INSERT INTO decisions SELECT id,?,? FROM orders WHERE id=? AND live=? AND review IS NOT NULL
          AND state IN ('review','paid') AND (?='close' OR player IS NOT NULL)`,
          decision,c.now(),order,Number(c.config.live),decision),guard(c),
        c.q('UPDATE orders SET paid=?,review=NULL WHERE id=?',Number(decision==='give'),order)
      ],null,order)
    } catch (error) {
      const row = await c.q('SELECT * FROM orders WHERE id=?',order).first()
      check(row?.review && ['review','paid'].includes(row.state) && row.live === Number(c.config.live) &&
        (decision==='close' || row.player),'not_review',409)
      throw error
    }
    return {ok:true}
  }
  if (action === 'trouble') {
    shape(body,['action'])
    return (await c.q(`SELECT id,player,item,price,currency,state,session,intent,created,coalesce(review,'duplicate') AS reason
      FROM orders AS o WHERE state='review' OR (state='paid' AND (review IS NOT NULL OR EXISTS(
        SELECT 1 FROM orders WHERE player=o.player AND item=o.item AND state='paid' AND id<>o.id)))
      ORDER BY created DESC,id DESC LIMIT 100`).all()).results
  }
  if (action === 'sales' || action === 'dead') {
    shape(body,['action'])
    const query = action === 'sales' ?
      `SELECT id,player,item,price,currency,created,state,revoked,session,intent,decision,decided
        FROM orders LEFT JOIN decisions ON order_id=id ORDER BY created DESC LIMIT 100` :
      'SELECT * FROM outbox WHERE dead=1 ORDER BY id DESC LIMIT 100'
    return (await c.q(query).all()).results
  }
  if (action === 'items') {
    shape(body,['action','player'])
    return (await c.q('SELECT item FROM owned WHERE player=?',player).all()).results
  }
  shape(body,['action','player','item'])
  check(['grant','take'].includes(action) && c.config.items.some(i => i.id === item))
  check(await c.q('SELECT id FROM players WHERE id=?',player).first(),'player')
  if (action === 'grant') {
    await registerItems(c)
    await c.q('INSERT OR IGNORE INTO grants VALUES(?,?)',player,item).run()
  } else await c.db.batch([c.q('DELETE FROM grants WHERE player=? AND item=?',player,item),
    c.q('UPDATE orders SET revoked=1 WHERE player=? AND item=? AND paid=1',player,item)])
  return {ok:true}
}
