import test from 'node:test'
import assert from 'node:assert/strict'
import { setup, source, secret } from './fake.js'
import { authenticator } from './auth.js'
import { rawSignature } from '../server/passkeys.js'
import { digest, context, parse, un64 } from '../server/core.js'

test('guest cookie, passkeys, merge duplicate ownership, export, leave and late refund',async () => {
  const {c,b,rows,browser,pay,send,event} = await setup({hooks:{
    kept:'https://example.invalid/kept',left:'https://example.invalid/left'
  }})
  const first = await b.request('/start',{}), player = first.value.player
  assert.equal(un64(player).length,16)
  assert.match(first.headers.get('set-cookie'),/^__Host-shop=[\w-]{43}; Secure; HttpOnly; SameSite=Lax; Path=\//)
  assert.equal(rows('sessions')[0].hash,await digest(b.cookie.split('=')[1]))
  const key = await authenticator(c), second = await authenticator(c)
  const create = await key.create(b)
  const {recovery} = await b.ok('/keep',create)
  assert.match(recovery,/^(?:[0-9A-HJKMNP-TV-Z]{5}-){5}[0-9A-HJKMNP-TV-Z]$/)
  assert.equal(rows('players')[0].recovery,await digest(recovery.replaceAll('-','')))
  assert.equal(await b.bad('/keep',create),'challenge')
  assert.deepEqual(await b.ok('/keep',await second.create(b)),{kept:true})
  const guest = browser()
  async function purchase(actor,item) {
    const s = pay((await actor.ok('/buy',{item})).order)
    await send(event('checkout.session.completed',s))
    return s.payment_intent
  }
  const intent = await purchase(b,'hat')
  await purchase(guest,'hat')
  await purchase(guest,'coat')
  const old = guest.cookie, proof = await second.get(guest,{count:2})
  assert.equal((await guest.ok('/back',proof)).player,player)
  assert.notEqual(guest.cookie,old)
  assert.equal(await guest.bad('/back',proof),'challenge')
  assert.deepEqual((await guest.ok('/me')).items,['coat','hat'])
  assert.equal(rows('players').length,1)
  assert.ok(rows('orders').every(o => o.player === player))
  await send(event('refund.created',{id:'one',payment_intent:intent,amount:200,status:'succeeded'}))
  assert.deepEqual((await guest.ok('/me')).items,['coat','hat'])
  const data = await guest.ok('/mine')
  assert.equal(data.credentials.length,2)
  assert.equal(data.orders.length,3)
  assert.ok(!JSON.stringify(data).includes(recovery))
  await guest.ok('/leave',{})
  for (const table of ['players','credentials','challenges','sessions','owned']) assert.deepEqual(rows(table),[])
  assert.deepEqual(rows('outbox').map(r => r.kind),['kept','left'])
  assert.ok(rows('orders').every(o => o.player === null))
  await send(event('refund.failed',{id:'one',payment_intent:intent,amount:200}))
  assert.deepEqual(rows('owned'),[])
})

test('recovery without WebAuthn is single-use, atomic and rotates every time',async () => {
  const {b,browser,rows} = await setup()
  const player = (await b.ok('/start',{})).player
  const {recovery} = await b.ok('/code',{})
  await b.bad('/code',{})
  const guests = [browser(),browser()]
  const result = await Promise.all(guests.map(g => g.request('/recover',{code:recovery})))
  const success = result.filter(r => r.status === 200)
  assert.equal(success.length,1)
  assert.equal(result.find(r => r.status !== 200).value.code,'recovery')
  assert.equal(rows('players').length,1)
  const next = success[0].value.recovery
  assert.notEqual(next,recovery)
  assert.equal(rows('players').find(r => r.id === player).recovery,await digest(next.replaceAll('-','')))
  await b.bad('/recover',{code:recovery})
  assert.equal((await b.ok('/recover',{code:next.toLowerCase().replaceAll('-',' ')})).player,player)
  await b.bad('/recover',{code:next})
})

test('creation rejects each bad field, session swaps, expired challenges, malformed keys and page copies',async () => {
  const {b,c,browser,tick,rows} = await setup()
  const key = await authenticator(c)
  for (const o of [
    {client:{type:'webauthn.get'}},{client:{challenge:secret()}},{client:{origin:c.config.origin+'/'}},
    {client:{crossOrigin:true}},{rp:'example.invalid'},{flags:68},{flags:65},{flags:5},{flags:197},
    {alg:39},{key:k => [...k,0]},{key:k => k.slice(0,-1)},
    {key:k => [191,...k.slice(1)]},{key:k => [165,1,2,1,...k.slice(4)]},
    {key:k => k.map((v,i) => i===6 ? 2 : v)},{key:k => k.map((v,i) => i>=10 ? 0 : v)},
    {key:k => [165,24,1,...k.slice(2)]}
  ]) await b.bad('/keep',await key.create(b,o))
  await b.bad('/keep',{...await key.create(b),id:secret()})
  await b.bad('/keep',{...await key.create(b),publicKey:secret()})
  const valid = await key.create(b)
  await browser().bad('/keep',valid)
  tick(300000)
  assert.equal(await b.bad('/keep',valid),'challenge')
  assert.deepEqual(rows('credentials'),[])
})

test('assertion type, challenge, origin, RP, UV, UP, signature, user handle and counter',async () => {
  const {b,c,rows,browser,tick} = await setup()
  const key = await authenticator(c)
  await b.ok('/keep',await key.create(b))
  const guest = browser()
  for (const o of [{client:{type:'webauthn.create'}},{client:{origin:'https://example.invalid'}},
    {client:{challenge:secret()}},{client:{crossOrigin:true}},{rp:'example.invalid'},{flags:1},{flags:4},{flags:69}])
    await guest.bad('/back',await key.get(guest,{count:2,...o}))
  const expired = await key.get(guest,{count:2})
  tick(300001)
  await guest.bad('/back',expired)
  for (const k of ['id','user','signature','client','auth']) {
    const p = await key.get(guest,{count:2})
    await guest.bad('/back',{...p,[k]:key.tamper(p[k])})
  }
  assert.equal(rows('credentials')[0].counter,1)
  for (const count of [1,0]) assert.equal(await guest.bad('/back',await key.get(guest,{count})),'counter')
  assert.equal(rows('credentials')[0].warning,c.now())
  await guest.ok('/back',await key.get(guest,{count:3}))
  assert.equal(await guest.bad('/back',await key.get(guest,{count:2})),'counter')
  const zero = await authenticator(c)
  await guest.ok('/keep',await zero.create(guest,{count:0}))
  await guest.ok('/back',await zero.get(guest,{count:0}))
})

test('DER integers and lengths must be minimal, positive and within P-256 range',() => {
  function der(r,s=[1]) { return [48,4+r.length+s.length,2,r.length,...r,2,s.length,...s] }
  const order = Buffer.from('ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551','hex')
  for (const bad of [[],[48,0],der([]),der([0]),der([128]),der([0,1]),der([0,...order]),
    der([1],[0,...order]),der([1,...order]),[...der([1]),0],der([1]).slice(0,-1),
    [49,...der([1]).slice(1)],[48,6,3,1,1,2,1,1],[48,7,2,1,1,2,1,1,0]])
    assert.throws(() => rawSignature(Uint8Array.from(bad)))
  assert.equal(rawSignature(Uint8Array.from(der([0,128])))[31],128)
})

test('strict request shapes, attack from another origin, address and session limits, admin tools',async () => {
  const {c,b,rows} = await setup()
  for (const Origin of ['null','','https://example.invalid',c.config.origin+'/'])
    assert.equal(await b.bad('/buy',{item:'hat'},{Origin}),'origin')
  await b.bad('/buy',{item:'hat'},{'Content-Type':'text/plain'})
  await b.bad('/code',{unexpected:'x'})
  await b.bad('/leave',[])
  await b.bad('/leave',null)
  await b.bad('/leave',{}, {},'{')
  assert.equal(await b.bad('/leave',{}, {},' '.repeat(24577)),'size')
  assert.equal(await b.bad('/webhook',{}, {},' '.repeat(65537)),'size')
  assert.equal(rows('players').length,0)
  const player = (await b.ok('/start',{})).player
  const headers = {Authorization:'Bearer '+c.env.ADMIN_KEY}
  const action = (action,fields) => b.ok('/admin',{action,...fields},headers)
  await b.bad('/admin',{action:'sales'})
  await action('grant',{player,item:'coat'})
  assert.deepEqual(await action('items',{player}),[{item:'coat'}])
  await action('take',{player,item:'coat'})
  assert.deepEqual(await action('items',{player}),[])
  for (const k of ['ADDRESS_LIMIT','SESSION_LIMIT']) {
    c.env[k] = {limit:async () => ({success:false})}
    assert.equal(await b.bad('/me'),'limit')
    delete c.env[k]
  }
})

test('configuration fails closed and supports the default seller',async () => {
  const {c} = await setup()
  assert.equal(parse(source.replace('seller = "stripe"','')).seller,'stripe')
  for (const s of [source.replace('false','true'),source.replace('stripe','unknown'),
    source.replace('# bought','bought').replace('https:','http:'),source.replace('200','-1'),
    source.replace('"hat"','"coat"'),source+'\nextra = true']) assert.throws(() => parse(s))
  assert.throws(() => context({...c,env:{...c.env,STRIPE_KEY:'sk_live_'+secret()}},c.config))
  assert.throws(() => context(c,{...c.config,live:true}))
})

test('a failed merge rolls back recovery, sessions, grants and order ownership together',async () => {
  const {b,c,browser,rows} = await setup()
  const {recovery} = await b.ok('/code',{})
  const guest = browser(), player = (await guest.ok('/start',{})).player
  await guest.ok('/buy',{item:'coat'})
  await c.q('INSERT INTO grants VALUES(?,?)',player,'hat').run()
  c.db.sql.exec("CREATE TRIGGER stop_merge BEFORE DELETE ON players BEGIN SELECT RAISE(ABORT,'stop'); END")
  assert.equal((await guest.request('/recover',{code:recovery})).status,500)
  assert.equal(rows('players').length,2)
  assert.equal(rows('sessions').length,2)
  assert.equal(rows('orders')[0].player,player)
  assert.equal(rows('grants')[0].player,player)
  c.db.sql.exec('DROP TRIGGER stop_merge')
  const result = await guest.ok('/recover',{code:recovery})
  assert.equal(rows('orders')[0].player,result.player)
  assert.equal(rows('grants')[0].player,result.player)
  assert.equal(rows('sessions').length,1)
  assert.equal(rows('players').length,1)
})

test('packed attestation, device labels, exclusions and one extension map on each ceremony',async () => {
  const {c,b,browser} = await setup({title:'Catalog'})
  const key = await authenticator(c)
  const extra = [161,107,...Buffer.from('credProtect'),2]
  const created = await key.create(b,{fmt:'packed',flags:197,extra,
    statement:[162,99,97,108,103,38,99,120,53,99,129,66,1,2]})
  await b.ok('/keep',created)
  const options = await b.ok('/keep/start',{})
  assert.equal(options.rp.name,'Catalog')
  assert.equal(options.user.displayName,'Catalog player '+options.user.id.slice(0,6))
  assert.deepEqual(options.excludeCredentials,[{type:'public-key',id:created.id}])
  const visitor = browser()
  for (const data of [[],[160,160],[161,97,1],[128],[162,1,1,1,2],[191,255]]) {
    await visitor.bad('/back',await key.get(visitor,{count:2,flags:133,extra:data}))
    await b.bad('/keep',await key.create(b,{flags:197,extra:data}))
  }
  await visitor.bad('/back',await key.get(visitor,{count:2,extra}))
  await visitor.ok('/back',await key.get(visitor,{count:2,flags:133,extra}))
  assert.deepEqual((await visitor.ok('/leave',{})).credentials,[created.id])
})

test('anonymous reads are free, session slides daily, sweep protects orders, grants and kept players',async () => {
  const {b,c,rows,tick,browser,event,send,pay} = await setup()
  const {sweep} = await import('../server/orders.js')
  const day = 86400000
  assert.deepEqual(await b.ok('/me'),{player:null,items:[],kept:false,atRisk:false,version:'0'})
  assert.equal(b.cookie,'')
  assert.deepEqual(rows('players'),[])
  const {order} = await b.ok('/buy',{item:'hat'})
  await send(event('checkout.session.completed',pay(order)))
  assert.equal((await b.ok('/me')).atRisk,true)
  const first = rows('sessions')[0]
  assert.equal(first.expires,c.now()+400*day)
  tick(day-1)
  assert.equal((await b.request('/me')).headers.get('set-cookie'),null)
  tick(1)
  const refreshed = await Promise.all([b.request('/me'),b.request('/me')])
  assert.equal(refreshed.filter(r => r.headers.has('set-cookie')).length,1)
  assert.match(refreshed.find(r=>r.headers.has('set-cookie')).headers.get('set-cookie'),/Max-Age=34560000/)
  assert.equal(rows('sessions')[0].expires,first.expires+day)
  await b.ok('/code',{})
  assert.equal((await b.ok('/me')).atRisk,false)
  const unused = await browser().ok('/start',{})
  const granted = await browser().ok('/start',{})
  await c.q('INSERT INTO grants VALUES(?,?)',granted.player,'coat').run()
  await browser().ok('/buy',{item:'coat'})
  await browser().ok('/code',{})
  tick(401*day)
  await sweep(c)
  assert.equal(rows('sessions').length,0)
  assert.equal(rows('players').length,4)
  assert.ok(!rows('players').some(row=>row.id === unused.player))
})

test('unexpected faults are sanitized 500s and bad input stays a 400',async t => {
  const {b,c} = await setup()
  const logs = t.mock.method(console,'error',()=>{})
  const privateValue = secret()
  for (const Fault of [TypeError,RangeError]) {
    c.env.ADDRESS_LIMIT = {limit:()=>{throw new Fault(privateValue)}}
    const res = await b.request('/me')
    assert.equal(res.status,500)
    const [entry] = logs.mock.calls.at(-1).arguments
    assert.deepEqual(Object.keys(entry),['route','code','name','place'])
    assert.equal(entry.name,Fault.name)
    assert.equal(entry.route,'GET /me')
    assert.ok(!JSON.stringify(entry).includes(privateValue))
  }
  delete c.env.ADDRESS_LIMIT
  assert.equal(await b.bad('/keep',{client:'A',attestation:'A',id:'A'}),'session')
  await b.ok('/start',{})
  assert.equal(await b.bad('/keep',{client:'A',attestation:'A',id:'A'}),'invalid')
  assert.equal(logs.mock.calls.length,2)
})

test('restricted keys accept only the configured mode',async () => {
  const {c} = await setup()
  for (const live of [false,true]) {
    const settings = {...c.config,live,local:false}
    const env = {...c.env,STRIPE_KEY:(live ? 'rk_live_' : 'rk_test_')+secret()}
    assert.doesNotThrow(()=>context({...c,env},settings))
    assert.throws(()=>context({...c,env},{...settings,live:!live}))
  }
})

test('an existing recovery code upgrades once and an invalid attempt creates no guest',async () => {
  const {c,b,rows} = await setup()
  const original = secret().slice(0,32)
  await c.q('INSERT INTO players VALUES(?,?)',secret().slice(0,22),await digest(original)).run()
  await b.bad('/recover',{code:'wrong'})
  assert.equal(rows('players').length,1)
  assert.equal(rows('sessions').length,0)
  const {recovery} = await b.ok('/recover',{code:original})
  assert.equal(recovery.replaceAll('-','').length,26)
  await b.bad('/recover',{code:original})
  assert.ok((await b.ok('/recover',{code:recovery.toLowerCase()})).kept)
})

test('cancelled login expires after two days without sliding, buying or keeping promotes it',async () => {
  const {sweep} = await import('../server/orders.js')
  const day = 86400000
  for (const action of ['cancel','buy','keep','code']) {
    const {b,c,rows,tick} = await setup()
    const result = await b.request('/back/start',{})
    assert.match(result.headers.get('set-cookie'),/Max-Age=172800/)
    assert.equal(rows('sessions')[0].expires,c.now()+2*day)
    tick(day)
    assert.equal((await b.request('/me')).headers.get('set-cookie'),null)
    if (action !== 'cancel') {
      const input = action === 'buy' ? {item:'hat'} : action === 'keep' ? await (await authenticator(c)).create(b) : {}
      const res = await b.request('/'+action,input)
      assert.equal(res.status,200)
      assert.match(res.headers.get('set-cookie'),/Max-Age=34560000/)
      assert.equal(rows('sessions')[0].expires,c.now()+400*day)
    }
    tick(day)
    await sweep(c)
    assert.equal(rows('players').length,action === 'cancel' ? 0 : 1)
    assert.equal(rows('sessions').length,action === 'cancel' ? 0 : 1)
  }
})
