import test from 'node:test'
import assert from 'node:assert/strict'
import { setup } from '../test/fake.js'
import { inspectToken } from '../test/token.js'

test('proof Worker and page exchange real tokens before and after a signed refund, in process',async () => {
  const {default:worker} = await import('./proof.js')
  const {c,event,pay,signed} = await setup({origin:'http://localhost:8791'})
  const {TOKEN_KEY,USER_KEY,STRIPE_HOOK_SECRET:secret} = c.env
  const origin = c.config.origin, env = {DB:c.db}
  let cookie = ''
  globalThis.fetch = async (url,options) => {
    if (url === 'http://127.0.0.1:8942/state') return Response.json({TOKEN_KEY,USER_KEY,secret,offset:0})
    if (url.startsWith('http://127.0.0.1:8942/v1/')) {
      c.env.STRIPE_KEY = 'rk_test_'+secret
      return c.fetch(url.replace('http://127.0.0.1:8942','https://api.stripe.com'),options)
    }
    const request = new Request(origin+url,{...options,headers:{...options?.headers,Origin:origin,Cookie:cookie}})
    const response = await worker.fetch(request,env)
    cookie = response.headers.get('set-cookie')?.split(';')[0] ?? cookie
    return response
  }
  globalThis.location = {search:''}
  const {shop} = await import('../page.js?worker')
  const post = async (path,input,headers) => {
    const response = await fetch('/shop/api/'+path,{method:'POST',headers:{'Content-Type':'application/json',...headers},
      body:JSON.stringify(input)})
    assert.equal(response.status,200)
    return response.json()
  }
  const hook = e => post('webhook',e,signed(e))
  assert.equal((await shop.me()).player,null)
  assert.equal(await shop.pass(),null)
  const session = pay((await post('buy',{item:'hat'})).order)
  await hook(event('checkout.session.completed',session))
  assert.equal((await shop.me()).atRisk,true)
  const first = inspectToken(await shop.pass(),TOKEN_KEY)
  assert.deepEqual(first.owned,[1])
  await hook(event('refund.created',{id:'refund',payment_intent:session.payment_intent,amount:200,status:'succeeded'}))
  assert.deepEqual((await shop.me()).items,[])
  const second = inspectToken(await shop.pass(),TOKEN_KEY)
  assert.equal(first.user,second.user)
  assert.deepEqual(second.owned,[])
})
