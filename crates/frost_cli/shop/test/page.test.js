import test from 'node:test'
import assert from 'node:assert/strict'
import { preview } from '../local.mjs'
import { setup,handle } from './fake.js'

test('offline preview, browser API, recovery, redirects, frames and errors as values',async () => {
  const serve = await preview()
  const origin = 'http://localhost:8787'
  const storage = new Map(), redirects = []
  const page = {
    sessionStorage:{setItem:(k,v)=>storage.set(k,v),getItem:k=>storage.get(k),removeItem:k=>storage.delete(k)},
    location:{href:origin+'/play?x=1#place',origin,search:'',assign:url=>redirects.push(url),replace:url=>redirects.push(url)}
  }
  Object.assign(globalThis,page,{window:page,top:page})
  let cookie = ''
  globalThis.fetch = async (path,options) => {
    const res = await serve(new Request(origin+path,{...options,headers:{...options.headers,Origin:origin,Cookie:cookie}}))
    cookie = res.headers.get('set-cookie')?.split(';')[0] ?? cookie
    return res
  }
  const {shop} = await import('../page.js')
  let changes = 0
  shop.addEventListener('change',() => changes++)
  assert.equal((await shop.me()).passkeys,false)
  assert.deepEqual(await shop.back(),{code:'no_passkeys'})
  assert.deepEqual(await shop.keep(),{code:'no_passkeys'})
  const {recovery} = await shop.keep(true)
  assert.equal(changes,1)
  assert.ok((await shop.recover(recovery)).recovery)
  assert.equal(changes,2)
  assert.equal((await shop.recover(recovery)).code,'recovery')
  const {order} = await shop.buy('hat')
  assert.equal(redirects[0],origin+'/?shop_return='+order)
  location.search = '?shop_return='+order
  const after = (await import('../page.js?return')).shop
  assert.deepEqual((await after.me()).items,['hat'])
  assert.equal(redirects[1],location.href)
  assert.equal(storage.size,0)
  assert.match(await after.pass(),/^02[0-9a-f]+$/)
  assert.equal((await after.mine()).orders.length,1)
  globalThis.top = {}
  page.open = () => null
  assert.equal((await after.buy('coat')).code,'popup')
  const tab = {...page,opener:page,close(){}}
  page.open = () => tab
  assert.ok((await after.buy('coat')).order)
  assert.equal(tab.opener,null)
  assert.equal(redirects.length,3)
  location.search = ''
  assert.ok((await after.leave()).left)
  assert.deepEqual((await after.me()).items,[])
  globalThis.fetch = async (path,options) => serve(new Request(origin+path,{...options,headers:{...options.headers,Origin:origin}}))
  const blocked = (await import('../page.js?cookies')).shop
  assert.equal((await blocked.buy('hat')).code,'cookies')
  globalThis.fetch = async () => { throw new TypeError() }
  assert.equal((await after.me()).code,'unavailable')
})

test('a checkout redirect to an unexpected domain is refused on retry',async () => {
  const {c,b,payments} = await setup()
  const {order} = await b.ok('/buy',{item:'hat'})
  const real = payments.get(order)
  real.url = 'https://example.invalid/checkout'
  assert.equal((await b.request('/buy',{item:'hat'})).status,502)
  const request = new Request(c.config.origin+'/shop/api/me')
  assert.equal((await handle(request,c,c.config)).status,200)
})

test('opaque token cache renews early, refuses expired results and gives up in two seconds',async t => {
  const {shop} = await import('../page.js?relay')
  t.mock.timers.enable({apis:['Date','setTimeout'],now:100000})
  let calls = 0, aborted = false
  globalThis.fetch = async () => Response.json({token:String(++calls),expires:Math.floor(Date.now()/1000)+60})
  assert.equal(await shop.pass(),'1')
  assert.equal(await shop.pass(),'1')
  t.mock.timers.tick(31000)
  assert.equal(await shop.pass(),'2')
  t.mock.timers.tick(60000)
  globalThis.fetch = async () => Response.json({token:'stale',expires:191})
  assert.equal(await shop.pass(),null)
  globalThis.fetch = (_,options) => new Promise(()=>options.signal.addEventListener('abort',()=>{aborted=true}))
  const pending = shop.pass()
  t.mock.timers.tick(2000)
  assert.equal(await pending,null)
  assert.ok(aborted)
  globalThis.fetch = async () => { throw new TypeError() }
  assert.equal(await shop.pass(),null)
})

test('page converts exclusion IDs and signals removed credentials even if the device declines',async t => {
  globalThis.location = {search:''}
  const {shop} = await import('../page.js?devices')
  const seen = []
  globalThis.PublicKeyCredential = {async signalUnknownCredential(options) { seen.push(options); throw Error() }}
  Object.defineProperty(navigator,'credentials',{configurable:true,value:{
    get(){}, async create({publicKey}) {
      assert.deepEqual(publicKey.excludeCredentials[0].id,Uint8Array.of(1))
      return {rawId:[1],response:{clientDataJSON:[2],attestationObject:[3]}}
    }
  }})
  t.after(() => { delete navigator.credentials; delete globalThis.PublicKeyCredential })
  globalThis.fetch = async path => Response.json(path.endsWith('/start') ?
    {challenge:'AQ',user:{id:'Ag'},excludeCredentials:[{id:'AQ'}]} :
    path.endsWith('/leave') ? {rpId:'localhost',credentials:['AQ']} : {kept:true})
  assert.ok((await shop.keep()).kept)
  assert.ok((await shop.leave()).left)
  assert.deepEqual(seen,[{rpId:'localhost',credentialId:'AQ'}])
})

test('anonymous pass is immediate, version and room scope the cache, inventory changes invalidate it',async () => {
  globalThis.location = {search:''}
  const {shop} = await import('../page.js?inventory')
  let state = {player:null,items:[],version:'1.2'}, n = 0
  globalThis.fetch = async (path,options) => {
    if (path.endsWith('/me')) return Response.json(state)
    assert.ok(path.endsWith('/pass'))
    const body = JSON.parse(options.body)
    return Response.json({token:[body.version,body.room,++n].join('/'),expires:Math.floor(Date.now()/1000)+600})
  }
  await shop.me()
  assert.equal(await shop.pass(),null)
  assert.equal(n,0)
  state = {...state,player:'guest',items:['hat']}
  await shop.me()
  assert.equal(await shop.pass(),'1.2//1')
  assert.equal(await shop.pass(),'1.2//1')
  assert.equal(await shop.pass('1.3','K7MX2Q'),'1.3/K7MX2Q/2')
  assert.equal(await shop.pass('1.3'),'1.3//3')
  state.items = []
  await shop.me()
  assert.equal(await shop.pass('1.3'),'1.3//4')
})
