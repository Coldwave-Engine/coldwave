import { createHmac } from 'node:crypto'
import { database } from './db.js'
import { b64, context, parse } from '../server/core.js'
import { version } from '../server/stripe.js'
import assert from 'node:assert/strict'
export const {handle} = await import('../server/worker.js')
export const source = `game = "com.example.game"
version = "0"
origin = "http://localhost:8787"
seller = "stripe"
live = false
[hooks]
# bought = "https://example.invalid/bought"
` + ['hat','coat','golden-kettle'].map((id,i) => `[[items]]
id = "${id}"
number = ${i+1}
name = "${id}"
price = ${(i+1)*200}
currency = "usd"
tax_code = "txcd_10000000"
picture = "https://example.invalid/item.png"
`).join('')
export const random = n => crypto.getRandomValues(new Uint8Array(n))
export const secret = () => b64(random(32))

export async function setup(options = {}) {
  const config = {...parse(source),...options}
  const env = {
    TOKEN_KEY:Buffer.from(random(32)).toString('hex'),USER_KEY:Buffer.from(random(32)).toString('hex'),
    STRIPE_KEY:(config.live ? 'sk_live_' : 'sk_test_')+secret(), STRIPE_HOOK_SECRET:secret(),
    ADMIN_KEY:secret(),HOOK_SECRET:secret()
  }
  let time = Date.now()
  const payments = new Map(), requests = [], deliveries = []
  async function fetch(url, init) {
    if (!['manual','follow'].includes(init.redirect)) throw new TypeError('Invalid redirect value')
    assert.equal(init.redirect,'manual')
    if (!url.startsWith('https://api.stripe.com/')) {
      deliveries.push({url,...init})
      return new Response(null,{status:503})
    }
    const {headers,body,method} = init
    assert.equal(headers.Authorization,'Bearer '+env.STRIPE_KEY)
    assert.equal(headers['Stripe-Version'],version)

    requests.push({url,...init})
    if (method === 'GET') return Response.json([...payments.values()].find(p => url.endsWith('/'+p.id)))
    assert.equal(url,'https://api.stripe.com/v1/checkout/sessions')
    const form = Object.fromEntries(new URLSearchParams(body))
    const id = headers['Idempotency-Key']
    assert.equal(form.client_reference_id,id)
    assert.equal(form['metadata[order]'],id)
    assert.equal(form.mode,'payment')
    assert.equal(form['adaptive_pricing[enabled]'],'false')
    assert.equal(form['line_items[0][quantity]'],'1')
    assert.equal(form['managed_payments[enabled]'],config.seller === 'stripe' ? 'true' : undefined)
    assert.equal(form.success_url,config.origin+'/?shop_return='+id)
    assert.equal(form.cancel_url,config.origin+'/?shop_cancel='+id)
    assert.ok(c.db.sql.prepare('SELECT * FROM orders WHERE id=?').get(id))
    if (!payments.has(id)) payments.set(id,{
      id:'cs_'+id,client_reference_id:id,metadata:{order:id},payment_intent:'pi_'+id,
      currency:form['line_items[0][price_data][currency]'],
      amount_total:Number(form['line_items[0][price_data][unit_amount]']),
      status:'open',payment_status:'unpaid',livemode:config.live,url:'https://checkout.stripe.com/'+id
    })
    return Response.json(payments.get(id))
  }
  const c = context({env,db:database(),random,fetch,now:() => time},config)
  function browser() {
    const b = {cookie:'',async request(path,input,headers = {},raw) {
      const req = new Request(config.origin+path,{method:input === undefined ? 'GET':'POST',
        headers:{'Content-Type':'application/json',Origin:config.origin,Cookie:b.cookie,...headers},
        body:raw ?? JSON.stringify(input)})
      const res = await handle(req,c,config)
      const cookie = res.headers.get('set-cookie')
      if (cookie) b.cookie = cookie.split(';')[0]
      assert.equal(res.headers.get('cache-control'),'no-store')
      return {status:res.status,headers:res.headers,value:await res.json()}
    },async ok(...args) {
      const res = await b.request(...args)
      assert.equal(res.status,200,JSON.stringify(res.value))
      return res.value
    },async bad(...args) {
      const res = await b.request(...args)
      assert.ok(res.status >= 400 && res.status < 500,JSON.stringify(res.value))
      return res.value.code
    }}
    return b
  }
  function signed(event, offset=0) {
    const raw = JSON.stringify(event), t = Math.floor(time/1000)+offset
    const mac = createHmac('sha256',env.STRIPE_HOOK_SECRET).update(t+'.'+raw).digest('hex')
    return {'Stripe-Signature':`t=${t},v1=${'0'.repeat(64)},v0=ignore,v1=${mac}`}
  }
  const event = (type,object,id=secret()) => ({id,type,livemode:config.live,data:{object}})
  async function send(e) { return browser().ok('/webhook',e,signed(e)) }
  const pay = id => Object.assign(payments.get(id),{status:'complete',payment_status:'paid'})
  const rows = table => c.db.sql.prepare('SELECT * FROM '+table).all()
  return {c,b:browser(),browser,payments,requests,deliveries,event,send,signed,pay,rows,tick:ms => time+=ms}
}
