import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { parse } from '../server/core.js'
import { inspectToken } from '../test/token.js'
import { authenticator } from '../test/auth.js'
import { createHmac, randomUUID } from 'node:crypto'
import { spawn } from 'node:child_process'
import { setTimeout as wait } from 'node:timers/promises'

const origin = 'http://localhost:8791', port = 9341
const mock = async path => (await fetch('http://127.0.0.1:8942/'+path)).json()
async function hook(type,object,id=randomUUID(),forge=false) {
  const {secret,offset} = await mock('state')
  const body = JSON.stringify({id,type,livemode:false,data:{object}})
  const t = Math.floor((Date.now()+offset)/1000)
  const mac = createHmac('sha256',secret).update(t+'.'+body).digest('hex')
  const res = await fetch(origin+'/shop/api/webhook',{method:'POST',body,headers:{
    'Content-Type':'application/json','Stripe-Signature':`t=${t},v1=${forge ? '0'.repeat(64) : mac}`
  }})
  assert.equal(res.status,forge ? 400 : 200)
}

const config = parse(readFileSync(new URL('../shop.toml',import.meta.url),'utf8'))
const hat = config.items.find(item => item.id === 'hat').number
async function inventory(token,items) {
  const {TOKEN_KEY,offset} = await mock('state')
  const result = inspectToken(token,TOKEN_KEY)
  const now = Math.floor((Date.now()+offset)/1000)
  assert.ok(result.expires > now && result.expires <= now+600)
  assert.equal(result.game,config.game+'@'+config.version)
  assert.deepEqual(result.owned,items)
  return result.user
}

const chrome = spawn(process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  ['--headless=new','--disable-gpu','--no-first-run','--user-data-dir='+process.cwd()+'/chrome-'+randomUUID(),
    '--remote-debugging-port='+port,'about:blank'],{stdio:'ignore'})
let ws
try {
  await wait(3000)
  const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json()
  ws = new WebSocket(list.find(t=>t.type==='page').webSocketDebuggerUrl)
  await new Promise(resolve=>ws.onopen=resolve)
  let n = 0
  const pending = new Map()
  ws.onmessage = e => {
    const m = JSON.parse(e.data)
    pending.get(m.id)?.(m)
    pending.delete(m.id)
  }
  const cdp = (method,params={}) => new Promise((resolve,reject)=>{
    const id = ++n
    const timer = setTimeout(()=>reject(Error(method)),30000)
    pending.set(id,m=>{ clearTimeout(timer); m.error ? reject(Error(method)) : resolve(m.result) })
    ws.send(JSON.stringify({id,method,params}))
  })
  async function js(expression) {
    const result = await cdp('Runtime.evaluate',{expression:`(async()=>await (${expression}))()`,
      awaitPromise:true,returnByValue:true,userGesture:true})
    if (result.exceptionDetails) throw Error('browser evaluation failed')
    return result.result.value
  }
  const go = async () => { await cdp('Page.navigate',{url:origin+'/'}); await wait(1500) }
  const buy = item => js(`fetch('/shop/api/buy',{method:'POST',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({item:'${item}'})}).then(r=>r.json())`)
  await cdp('Page.enable')
  await cdp('Network.enable')
  await cdp('WebAuthn.enable')
  await cdp('WebAuthn.addVirtualAuthenticator',{options:{protocol:'ctap2',transport:'internal',
    hasResidentKey:true,hasUserVerification:true,isUserVerified:true,automaticPresenceSimulation:true}})
  await go()
  assert.equal((await js('shop.me()')).player,null)
  assert.equal(await js('shop.pass()'),null)
  const first = await buy('hat')
  assert.ok(first.order && (await buy('hat')).order === first.order)
  const s = await mock('pay?order='+first.order)
  const completed = 'checkout.session.completed', event = randomUUID()
  await hook(completed,s,event,true)
  await hook(completed,s,event)
  await hook(completed,s,event)
  await hook(completed,s)
  assert.equal((await js('shop.me()')).atRisk,true)
  const user = await inventory(await js('shop.pass()'),[hat])
  const renew = () => js("fetch('/shop/api/me').then(r=>r.json())")
  const expiry = async () => (await js("shop.mine()")).sessions[0].expires
  const before = await expiry()
  await mock('advance')
  assert.deepEqual((await renew()).items,['hat'])
  assert.ok(await expiry() >= before+86400000)
  console.log('OK guest, two taps, forged and repeated hooks, risk and renewal')

  await mock('fail')
  assert.equal((await buy('coat')).code,'stripe')
  await mock('advance')
  assert.ok((await buy('coat')).order)
  assert.equal((await js("shop.mine().then(m=>m.orders.filter(o=>o.state==='failed').length)")),1)
  console.log('OK abandoned checkout replaced')

  // Keep the real virtual credential. Exercise alternate attestation and ED encoding
  // on the registration response without changing its credential ID or public key.
  await js(`(() => {
    const real = navigator.credentials.create.bind(navigator.credentials)
    navigator.credentials.create = async options => {
      const key = await real(options)
      const data = [...new Uint8Array(key.response.getAuthenticatorData())]
      if (!(data[32]&128)) { data[32] |= 128; data.push(161,107,...new TextEncoder().encode('credProtect'),2) }
      const text = s => [96+s.length,...new TextEncoder().encode(s)]
      const obj = [163,...text('fmt'),...text('packed'),...text('attStmt'),161,...text('alg'),38,
        ...text('authData'),...(data.length<256 ? [88,data.length] : [89,data.length>>8,data.length&255]),...data]
      return {rawId:key.rawId,response:{clientDataJSON:key.response.clientDataJSON,attestationObject:new Uint8Array(obj)}}
    }
  })()`)
  assert.ok(await js('shop.keep().then(r=>r.kept)'))
  assert.equal((await js('shop.me()')).atRisk,false)
  const options = await js(`fetch('/shop/api/keep/start',{method:'POST',headers:{'Content-Type':'application/json'},
    body:'{}'}).then(r=>r.json())`)
  assert.equal(options.excludeCredentials.length,1)
  assert.ok(options.user.name.startsWith(options.rp.name+' player '))
  await cdp('Network.clearBrowserCookies')
  await go()
  assert.equal((await js('shop.me()')).player,null)
  assert.ok(await js('shop.back().then(r=>r.kept)'))
  assert.deepEqual((await js('shop.me()')).items,['hat'])
  console.log('OK device labels, exclusions, packed registration with extensions, discoverable login')

  // Device firmware controls ED. Use the same software key as the offline tests
  // to make workerd verify a signed extension and reject a second trailing map.
  const browser = {ok:(path,body) => js(`fetch('/shop/api'+${JSON.stringify(path)},{
    method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(${JSON.stringify(body)})
  }).then(r=>r.json())`)}
  const key = await authenticator({config:{origin,rp:'localhost'}})
  assert.ok((await browser.ok('/keep',await key.create(browser))).kept)
  const proof = extra => key.get(browser,{flags:133,count:2,extra})
  assert.equal((await browser.ok('/back',await proof([160,160]))).code,'invalid')
  assert.ok((await browser.ok('/back',await proof([161,97,120,245]))).kept)
  console.log('OK signed extension map, trailing map refused')

  assert.equal(await inventory(await js('shop.pass()'),[hat]),user)
  const refund = {id:randomUUID(),payment_intent:s.payment_intent,amount:s.amount_total}
  await hook('refund.created',{...refund,status:'succeeded'})
  assert.deepEqual((await js('shop.me()')).items,[])
  assert.equal(await inventory(await js('shop.pass()'),[]),user)
  console.log('OK version 2 token, HMAC, expiry, lasting ID and refunded inventory')
  await hook('refund.failed',{...refund,status:'failed'})
  assert.deepEqual((await js('shop.me()')).items,['hat'])
  await js(`(() => {
    const signal = PublicKeyCredential.signalUnknownCredential?.bind(PublicKeyCredential)
    PublicKeyCredential.signalUnknownCredential = options => { window.signaled = true; return signal?.(options) }
  })()`)
  assert.ok(await js('shop.leave().then(r=>r.left && window.signaled)'))
  assert.equal((await js('shop.me()')).player,null)
  console.log('OK refund, reversal, deletion and device signal')
} finally { ws?.close(); chrome.kill() }
