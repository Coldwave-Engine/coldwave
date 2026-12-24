import test from 'node:test'
import assert from 'node:assert/strict'
import { setup } from './fake.js'
import { settle, sweep } from '../server/orders.js'
import { drain } from '../server/hooks.js'
import { createHmac } from 'node:crypto'

const completed = 'checkout.session.completed'
const hooks = {bought:'https://example.invalid/bought',returned:'https://example.invalid/returned'}
const items = async b => (await b.ok('/me')).items
const buy = async (b,item='hat') => (await b.ok('/buy',{item})).order

test('server price, two taps, ten concurrent settlements, different session, both sellers',async () => {
  for (const seller of ['stripe','me']) {
    const {b,c,requests,rows,pay,browser,payments} = await setup({seller,hooks})
    await b.bad('/buy',{item:'hat',price:1})
    await b.bad('/buy',{item:'missing'})
    assert.equal(rows('players').length,0)
    await b.ok('/start',{})
    const ids = await Promise.all([buy(b),buy(b)])
    assert.equal(ids[0],ids[1])
    assert.equal(rows('orders').length,1)
    assert.equal(requests[0].body,new URLSearchParams(requests[0].body).toString())
    assert.equal(payments.size,1)
    const s = pay(ids[0]), order = rows('orders')[0]
    assert.equal(s.amount_total,200)
    assert.equal(s.currency,'usd')
    const other = pay(await buy(b,'coat'))
    for (const bad of [{id:other.id},{client_reference_id:'other'},{metadata:{}},
      {amount_total:201},{currency:'eur'}]) {
      await settle(c,order,{...s,...bad})
      assert.equal(rows('orders')[0].state,'review')
    }
    await assert.rejects(settle(c,order,{...s,livemode:true}))
    await settle(c,order,{...s,payment_status:'unpaid'})
    await browser().bad('/settle',{order:order.id})
    assert.deepEqual(await items(b),[])
    await Promise.all(Array.from({length:10},() => settle(c,order,s)))
    assert.deepEqual(await items(b),['hat'])
    assert.equal(rows('outbox').length,1)
    assert.equal(await b.bad('/buy',{item:'hat'}),'owned')
    await b.ok('/settle',{order:other.client_reference_id})
    assert.equal(requests.at(-1).method,'GET')
    assert.deepEqual(await items(b),['coat','hat'])
  }
})

test('lost webhook and interrupted creation use the same order and saved form',async () => {
  const {c,b,pay,requests,rows,tick} = await setup()
  const real = c.fetch
  c.fetch = async (...args) => { await real(...args); throw Error() }
  assert.equal((await b.request('/buy',{item:'hat'})).status,502)
  const id = rows('orders')[0].id
  c.config.items[0].price = 500
  c.fetch = real
  await sweep(c)
  assert.equal(requests.length,1)
  tick(3600000)
  await sweep(c)
  assert.equal(requests[0].body,requests[1].body)
  pay(id)
  await sweep(c)
  assert.equal(requests.length,2)
  tick(3600000)
  await Promise.all([sweep(c),sweep(c)])
  assert.equal(requests.length,3)
  assert.deepEqual(await items(b),['hat'])
})

test('signature over raw bytes, tolerance, repeats, test/live and transactional rollback',async () => {
  const {b,pay,event,signed,send,rows,c} = await setup({hooks,live:true,local:false,origin:'https://example.invalid'})
  const e = event(completed,pay(await buy(b)))
  for (const offset of [-301,301]) await b.bad('/webhook',e,signed(e,offset))
  await b.bad('/webhook',e,signed(e),' '+JSON.stringify(e))
  await b.bad('/webhook',e,{'Stripe-Signature':'t=123,v1=fake'})
  await send({...e,livemode:false})
  await send({...e,type:'unknown'})
  assert.equal(rows('events').length,0)
  c.db.sql.exec("CREATE TRIGGER crash BEFORE INSERT ON outbox BEGIN SELECT RAISE(ABORT,'crash'); END")
  assert.equal((await b.request('/webhook',e,signed(e))).status,500)
  assert.equal(rows('events').length,0)
  assert.equal(rows('orders')[0].paid,0)
  c.db.sql.exec('DROP TRIGGER crash')
  await Promise.all([send(e),send(e),send(e)])
  assert.equal(rows('events').length,1)
  assert.equal(rows('outbox').length,1)
})

test('expiry and async failure release checkout, later paid wins',async () => {
  const {b,payments,event,send,pay} = await setup()
  const id = await buy(b)
  await send(event('checkout.session.expired',payments.get(id)))
  const next = await buy(b)
  assert.notEqual(next,id)
  const failure = event('checkout.session.async_payment_failed',{...payments.get(next)})
  await send(failure)
  await send(event('checkout.session.async_payment_succeeded',pay(next)))
  await send({...failure,id:'again'})
  assert.deepEqual(await items(b),['hat'])
})

test('every ordering, with each event appearing once or twice, including separated repeats', async () => {
  const {b,c,event,send,pay,rows} = await setup()
  const s = pay(await buy(b)), object = {id:'adjustment',payment_intent:s.payment_intent,amount:s.amount_total}
  const events = [event(completed,s),event('refund.created',{...object,status:'succeeded'}),
    event('refund.failed',{...object,status:'failed'}),event('charge.dispute.created',object),
    event('charge.dispute.closed',{...object,status:'won'})]
  // Every unique permutation, and every possible next duplicate at every prefix.
  // An idempotent self-loop cannot change any possible suffix.
  let leaves = 0
  async function visit(seen) {
    const paid = seen.has(0), refunded = seen.has(1) && !seen.has(2), disputed = seen.has(3) && !seen.has(4)
    assert.equal(rows('orders')[0].state,!paid ? 'open' : refunded ? 'refunded' : disputed ? 'disputed' : 'paid')
    assert.equal(rows('owned').length,Number(paid && !refunded && !disputed))
    assert.equal(rows('events').length,seen.size)
    if (seen.size === events.length) leaves++
    for (const [i,e] of events.entries()) {
      if (seen.has(i)) {
        const before = c.db.sql.prepare('SELECT total_changes() AS n').get().n
        await send(e)
        assert.equal(c.db.sql.prepare('SELECT total_changes() AS n').get().n,before)
      } else {
        await send(e)
        await visit(new Set([...seen,i]))
        c.db.sql.exec("DELETE FROM events; DELETE FROM refunds; DELETE FROM disputes; UPDATE orders SET state='open',paid=0,intent=NULL")
        for (const j of seen) await send(events[j])
      }
    }
  }
  await visit(new Set())
  assert.equal(leaves,120)
})

test('partial refunds add up, failed refund restores, lost dispute survives replay, leave then refund',async () => {
  const {b,pay,send,event,rows} = await setup({hooks})
  const s = pay(await buy(b)), ref = {payment_intent:s.payment_intent,amount:100,status:'succeeded'}
  await send(event(completed,s))
  await send(event('refund.updated',{...ref,id:'one'}))
  assert.deepEqual(await items(b),['hat'])
  await send(event('refund.created',{...ref,id:'two'}))
  assert.deepEqual(await items(b),[])
  await send(event('refund.failed',{...ref,id:'two'}))
  assert.deepEqual(await items(b),['hat'])
  await send(event('charge.dispute.closed',{...ref,id:'case',status:'lost'}))
  await send(event('charge.dispute.created',{...ref,id:'case'}))
  assert.deepEqual(await items(b),[])
  assert.deepEqual(rows('outbox').map(r=>r.kind),['bought','returned','bought','returned'])
  await b.ok('/leave',{})
  await send(event('refund.updated',{...ref,id:'three'}))
  assert.equal(rows('orders')[0].player,null)
  assert.deepEqual(rows('owned'),[])
  assert.equal(rows('refunds').length,3)
})

test('outbound hooks are signed, retried with increasing pauses, removed on success or marked dead',async () => {
  const {b,c,pay,event,send,rows,tick,deliveries} = await setup({hooks})
  await send(event(completed,pay(await buy(b))))
  assert.equal(deliveries.length,0)
  await Promise.all([drain(c),drain(c)])
  assert.equal(deliveries.length,1)
  const req = deliveries[0], t = Math.floor(c.now()/1000)
  assert.equal(req.url,hooks.bought)
  assert.equal(req.redirect,'manual')
  assert.ok(req.signal)
  const mac = createHmac('sha256',c.env.HOOK_SECRET).update(t+'.'+req.body).digest('hex')
  assert.equal(req.headers['Shop-Signature'],`t=${t},v1=${mac}`)
  assert.equal(rows('outbox')[0].due-c.now(),60000)
  tick(60000)
  await drain(c)
  assert.equal(rows('outbox')[0].due-c.now(),120000)
  tick(259200000)
  await drain(c)
  assert.equal(rows('outbox')[0].dead,1)
  await send(event(completed,pay(await buy(b,'coat'))))
  c.fetch = async () => new Response(null,{status:204})
  await drain(c)
  assert.equal(rows('outbox').length,1)
})

test('a signed test-mode refund cannot change a live order, even with its payment ID',async () => {
  const {b,pay,event,send,rows} = await setup({live:true,local:false,origin:'https://example.invalid'})
  const s = pay(await buy(b))
  await send(event(completed,s))
  const refund = event('refund.created',{id:'refund',payment_intent:s.payment_intent,amount:200,status:'succeeded'})
  await send({...refund,livemode:false})
  await send({...refund,data:{object:{...refund.data.object,livemode:false}}})
  assert.deepEqual(await items(b),['hat'])
  assert.deepEqual(rows('refunds'),[])
  await send(refund)
  assert.deepEqual(await items(b),[])
})

test('abandoned creation expires at 23 hours, late webhook ends, expired checkout retries immediately',async () => {
  const {b,c,tick,rows,payments,event,send} = await setup()
  const real = c.fetch
  c.fetch = async (...args) => { await real(...args); return new Response(null,{status:307}) }
  assert.equal((await b.request('/buy',{item:'hat'})).status,502)
  const original = rows('orders')[0]
  c.fetch = real
  tick(23*3600000)
  const next = await buy(b)
  assert.notEqual(next,original.id)
  assert.equal(rows('orders')[0].state,'failed')
  await send(event('checkout.session.expired',payments.get(original.id)))
  payments.get(next).status = 'expired'
  assert.notEqual(await buy(b),next)
  assert.deepEqual(rows('orders').map(o=>o.state),['failed','failed','open'])
})

test('manual redirects only, hook retries on 3xx, limited clients do not throttle Stripe',async () => {
  const {b,c,pay,event,send,rows} = await setup({hooks})
  await assert.rejects(c.fetch(hooks.bought,{redirect:'error'}),TypeError)
  const s = pay(await buy(b))
  c.env.ADDRESS_LIMIT = c.env.SESSION_LIMIT = {limit:async()=>({success:false})}
  await send(event(completed,s))
  assert.equal(rows('orders')[0].state,'paid')
  c.fetch = async () => new Response(null,{status:301})
  await drain(c)
  assert.equal(rows('outbox')[0].attempts,1)
  assert.ok(rows('outbox')[0].due>c.now())
})

test('mismatched payments acknowledged once, listed for review and never granted',async () => {
  for (const [reason,bad] of [['amount',{amount_total:1}],['currency',{currency:'eur'}],['session',{id:'other'}]]) {
    const {b,c,pay,rows,event,send} = await setup({hooks})
    const e = event(completed,{...pay(await buy(b)),...bad})
    await send(e)
    await send(e)
    assert.equal(rows('orders')[0].state,'review')
    assert.equal(rows('events').length,1)
    assert.deepEqual(rows('outbox'),[])
    assert.deepEqual(await items(b),[])
    const trouble = await b.ok('/admin',{action:'trouble'},{Authorization:'Bearer '+c.env.ADMIN_KEY})
    assert.equal(trouble[0].reason,reason)
    assert.equal(await b.bad('/buy',{item:'hat'}),'review')
  }
})

test('trouble finds both paid orders after merging duplicate purchases',async () => {
  const {b,c,browser,event,pay,send} = await setup()
  const {recovery} = await b.ok('/code',{}), visitor = browser()
  for (const actor of [b,visitor]) await send(event(completed,pay(await buy(actor))))
  await visitor.ok('/recover',{code:recovery})
  const trouble = await visitor.ok('/admin',{action:'trouble'},{Authorization:'Bearer '+c.env.ADMIN_KEY})
  assert.deepEqual(trouble.map(r=>r.reason),['duplicate','duplicate'])
})

test('sweep retires an unbound order and a surprising late payment becomes review',async () => {
  const {c,b,tick,rows,pay,event,send} = await setup()
  const real = c.fetch
  c.fetch = async (...args) => { await real(...args); throw Error() }
  assert.equal((await b.request('/buy',{item:'hat'})).status,502)
  tick(23*3600000)
  await sweep(c)
  assert.equal(rows('orders')[0].state,'failed')
  await send(event(completed,pay(rows('orders')[0].id)))
  assert.equal(rows('orders')[0].state,'review')
  assert.deepEqual(await items(b),[])
})

const admin = (f,action,fields={}) => f.b.ok('/admin',{action,...fields},{Authorization:'Bearer '+f.c.env.ADMIN_KEY})
test('review follows actual paid amount, refunds in either order and lost disputes release the item',async () => {
  for (const before of [true,false]) for (const lost of [true,false]) {
    const f = await setup({hooks}), {b,pay,event,send,rows} = f
    const order = await buy(b), s = {...pay(order),amount_total:175}
    const adjustment = event(lost ? 'charge.dispute.closed' : 'refund.created',
      {id:'adjustment',payment_intent:s.payment_intent,amount:175,status:lost ? 'lost' : 'succeeded'})
    if (before) await send(adjustment)
    await send(event(completed,s))
    assert.equal(rows('orders')[0].intent,s.payment_intent)
    if (!before) {
      assert.equal(rows('orders')[0].state,'review')
      await send(adjustment)
    }
    await send(event(completed,s))
    assert.equal(rows('orders')[0].state,lost ? 'lost' : 'refunded')
    assert.deepEqual(await admin(f,'trouble'),[])
    assert.deepEqual(rows('outbox'),[])
    assert.notEqual(await buy(b),order)
  }
})

test('owner decisions are final, audited, and give preserves later refund handling',async () => {
  for (const decision of ['give','close']) {
    const f = await setup({hooks}), {b,c,pay,event,send,rows} = f
    const order = await buy(b), s = {...pay(order),currency:'eur'}
    await send(event(completed,s))
    const input = {order,decision}
    await b.bad('/admin',{action:'settle',...input})
    await admin(f,'settle',input)
    assert.equal(await b.bad('/admin',{...input,action:'settle'},{Authorization:'Bearer '+c.env.ADMIN_KEY}),'not_review')
    await send(event(completed,s))
    await send(event(completed,{...s,currency:'usd'}))
    assert.deepEqual(await admin(f,'trouble'),[])
    assert.equal(rows('decisions').length,1)
    assert.deepEqual({...rows('decisions')[0]},{order_id:order,decision,decided:c.now()})
    assert.equal((await admin(f,'sales'))[0].decision,decision)
    assert.equal((await b.ok('/mine')).decisions[0].decision,decision)
    if (decision === 'give') {
      assert.deepEqual(await items(b),['hat'])
      await send(event('refund.created',{id:'refund',payment_intent:s.payment_intent,amount:200,status:'succeeded'}))
      assert.deepEqual(rows('outbox').map(r=>r.kind),['bought','returned'])
    } else {
      assert.equal(rows('orders')[0].state,'closed')
      assert.deepEqual(rows('outbox'),[])
    }
    assert.deepEqual(await items(b),[])
    assert.notEqual(await buy(b),order)
  }
})

test('review cannot steal an intent, and a give without one still works exactly once',async () => {
  const f = await setup({hooks}), {b,c,send,event,pay,rows} = f
  const first = pay(await buy(b))
  await send(event(completed,first))
  const order = await buy(b,'coat')
  await send(event(completed,{...pay(order),payment_intent:first.payment_intent}))
  assert.equal(rows('orders')[1].intent,null)
  assert.equal(rows('orders')[1].state,'review')
  const results = await Promise.all(['give','give'].map(decision => b.request('/admin',
    {action:'settle',order,decision},{Authorization:'Bearer '+c.env.ADMIN_KEY})))
  assert.deepEqual(results.map(r=>r.status).sort(),[200,409])
  await send(event('refund.created',{id:'r',payment_intent:first.payment_intent,amount:200,status:'succeeded'}))
  assert.deepEqual(await items(b),['coat'])
  assert.deepEqual(rows('outbox').map(r=>r.item),['hat','coat','hat'])
})

test('trouble shows at most the newest 100',async () => {
  const f = await setup()
  await f.c.db.batch(Array.from({length:105},(_,i) => f.c.q(`INSERT INTO orders
    (id,item,price,currency,created,live,state,review) VALUES(?,'hat',200,'usd',?,0,'review','amount')`,String(i),i)))
  const trouble = await admin(f,'trouble')
  assert.equal(trouble.length,100)
  assert.equal(trouble[0].created,104)
  assert.equal(trouble.at(-1).created,5)
})
