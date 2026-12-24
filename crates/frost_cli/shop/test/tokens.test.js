import test from 'node:test'
import assert from 'node:assert/strict'
import { createHmac } from 'node:crypto'
import { connectToken, registerItems } from '../server/tokens.js'
import { context, parse } from '../server/core.js'
import { inspectToken } from './token.js'
import { setup, source } from './fake.js'

const key = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f'
const common = {game:'com.example.duel@1.0', user:'9f3c1a7be0d24458a6c1d0f2b7e95a13'}

test('TOKEN.md 1 — empty inventory, no room',async () => {
  assert.equal(await connectToken(key,{...common,expires:1800000000,owned:[]}),
    '0200d2496b0000000000000000000014636f6d2e6578616d706c652e6475656c40312e302039663363316137626530643234343538613663316430663262376539356131330096b96a784d7af080085afdce59e063e2df14d5754e716748ff9a9cbfba4cb201')
})

test('TOKEN.md 2 — one room, items sorted numerically and deduplicated',async () => {
  assert.equal(await connectToken(key,{...common,expires:1800000600,room:'K7MX2Q',owned:[300,1,7,1]}),
    '0258d4496b000000004b374d58325114636f6d2e6578616d706c652e6475656c40312e3020396633633161376265306432343435386136633164306632623765393561313303010007002c01357ebfcf80ea97cd2ab1daa078c7ce60e692fed567e58d9da0c370d544b2a065')
})

test('TOKEN.md 3 — 64-bit expiry, UTF-8 length and largest item',async () => {
  const other = 'fff8f1eae3dcd5cec7c0b9b2aba49d968f88817a736c655e575049423b342d26'
  const fields = {expires:4294967301,game:'duel@0',user:Buffer.from('5a6fc3ab','hex').toString(),owned:[255,256,65535]}
  assert.equal(await connectToken(other,fields),
    '020500000001000000000000000000066475656c4030045a6fc3ab03ff000001ffffdcdeba8407aa86a6fe048812bf73d9e5bba04484a63c5b550dde1e4a4d244308')
})

test('token boundaries count bytes and reject overflow or malformed fields',async () => {
  const max = {game:'a'.repeat(126)+'@0',user:'é'.repeat(32),owned:Array.from({length:128},(_,i)=>i+1),expires:2n**64n-1n}
  assert.equal((await connectToken(key,max)).length,996)
  for (const change of [{expires:-1},{expires:2n**64n},{game:''},{game:max.game+'x'},{user:max.user+'x'},
    {room:'hello!'},{room:'ABC'},{owned:[...max.owned,129]},{owned:[0]},{owned:[3.5]},{owned:[65536]}])
    await assert.rejects(connectToken(key,{...max,...change}))
})

test('no account on anonymous pass, guest token, stable distinct ID, running version, refund',async () => {
  const {b,c,rows,pay,send,event,browser} = await setup()
  assert.deepEqual(await b.ok('/pass',{}),{token:null})
  assert.equal(b.cookie,'')
  assert.deepEqual(rows('players'),[])
  const s = pay((await b.ok('/buy',{item:'hat'})).order)
  await send(event('checkout.session.completed',s))
  const {player,kept} = await b.ok('/me')
  assert.equal(kept,false)
  const read = async (input={},actor=b) => {
    const {token,expires} = await actor.ok('/pass',input)
    const parsed = inspectToken(token,c.env.TOKEN_KEY)
    assert.equal(expires,Math.floor(c.now()/1000)+600)
    assert.equal(expires,parsed.expires)
    return parsed
  }
  const guest = await read({version:'1.2-beta',room:'K7MX2Q'})
  const user = createHmac('sha256',Buffer.from(c.env.USER_KEY,'hex')).update(player).digest('hex').slice(0,32)
  assert.notEqual(user,player)
  assert.deepEqual(guest,{game:c.config.game+'@1.2-beta',room:'K7MX2Q',user,owned:[1],expires:guest.expires})
  const other = browser()
  await other.ok('/start',{})
  assert.notEqual((await read({},other)).user,user)
  await b.ok('/code',{})
  assert.equal((await read()).user,user)
  await send(event('refund.created',{id:'refund',payment_intent:s.payment_intent,amount:s.amount_total,status:'succeeded'}))
  assert.deepEqual((await read()).owned,[])
  for (const input of [{version:'x@y'},{version:''},{version:'a\nb'},{version:'x'.repeat(65)},{version:1},
    {user:'a'},{owned:'1'},{game:'different'},{room:'lowerx'}]) await b.bad('/pass',input)
})

test('configuration requires separate raw keys, unique item numbers and no reuse after retirement',async () => {
  const {c} = await setup()
  const valid = {...c.env,TOKEN_KEY:key}
  for (const env of [{...valid,USER_KEY:key.toUpperCase()},{...valid,TOKEN_KEY:'0'.repeat(63)},
    {...valid,TOKEN_KEY:'g'.repeat(64)},{...valid,USER_KEY:''}]) assert.throws(()=>context({...c,env},c.config))
  assert.throws(()=>parse(source.replace('number = 1','')),/number/)
  for (const n of [0,2,65536]) assert.throws(()=>parse(source.replace('number = 1','number = '+n)))
  await registerItems(c)
  const retired = c.config.items.shift()
  await registerItems(c)
  c.config.items.push({...retired,id:'another'})
  await assert.rejects(registerItems(c))
  c.config.items.pop()
  c.config.items.push({...retired,number:4})
  await assert.rejects(registerItems(c))
})
