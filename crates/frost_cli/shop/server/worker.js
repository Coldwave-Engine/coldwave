import file from '../shop.toml'
import { bytes, check, context, equal, json, parse, Problem, report, shape } from './core.js'
import { cookie, identify, keep, leave, login, me, mine } from './players.js'
import { begin, verify } from './passkeys.js'
import { admin, buy, reconcile, sweep, webhook } from './orders.js'
import { pass } from './tokens.js'
import { drain } from './hooks.js'

const config = parse(file)
const routes = {
  'GET /me': async (c,a) => ({...await me(c,a),version:c.config.version}), 'POST /start': me, 'GET /mine': mine,
  'POST /keep/start': (c,a) => begin(c,a,'create'),
  'POST /back/start': (c,a) => begin(c,a,'get'),
  'POST /keep': async (c,a,b) => keep(c,a,await verify(c,a,b,'create')),
  'POST /back': async (c,a,b) => login(c,a,await verify(c,a,b,'get')),
  'POST /code': (c,a) => keep(c,a),
  'POST /recover': (c,a,b) => { shape(b,['code']); return login(c,a,null,b.code) },
  'POST /pass': pass, 'POST /leave': leave, 'POST /buy': buy, 'POST /settle': reconcile
}

async function body(request, max) {
  check(!(Number(request.headers.get('Content-Length')) > max),'size',413)
  const reader = request.body?.getReader(), data = new Uint8Array(max)
  let length = 0
  while (reader) {
    const {done,value} = await reader.read()
    if (done) break
    length += value.length
    check(length <= max,'size',413)
    data.set(value,length-value.length)
  }
  return data.subarray(0,length)
}

async function limit(binding,key) {
  if (binding) check((await binding.limit({key})).success,'limit',429)
}

/** @param {Request} request @param {import('./core.js').Dependencies} deps */
export async function handle(request,deps,settings = config) {
  const headers = { 'Cache-Control':'no-store','X-Content-Type-Options':'nosniff',
    'Content-Security-Policy':"default-src 'none'; frame-ancestors 'none'",
    'Referrer-Policy':'no-referrer','Cross-Origin-Resource-Policy':'same-origin' }
  let a, label = 'unknown'
  function reply(value,status = 200) {
    if (a?.token !== undefined) headers['Set-Cookie'] = cookie(a.token,a.temporary)
    return Response.json(value,{status,headers})
  }
  try {
    const url = new URL(request.url)
    const path = url.pathname.replace(/^\/shop\/api\//,'/'), route = request.method+' '+path
    check(url.origin === settings.origin && !url.search,'route',404)
    if (Object.hasOwn(routes,route) || ['POST /webhook','POST /admin'].includes(route)) label = route
    const c = context(deps,settings)
    if (route !== 'POST /webhook') await limit(c.env.ADDRESS_LIMIT,request.headers.get('CF-Connecting-IP') || 'local')
    let input
    if (request.method === 'POST') {
      const incoming = path === '/webhook'
      check(incoming || request.headers.get('Origin') === settings.origin,'origin',403)
      check(/^application\/json(?:\s*;\s*charset=utf-8)?$/i.test(request.headers.get('Content-Type')),'json',415)
      const raw = await body(request,incoming ? 65536 : 24576)
      if (incoming) {
        await webhook(c,request.headers.get('Stripe-Signature'),raw)
        return reply({ok:true})
      }
      input = json(raw)
      check(input?.constructor === Object)
      if (path === '/admin') {
        check(c.env.ADMIN_KEY && equal(bytes(request.headers.get('Authorization') || ''),
          bytes('Bearer '+c.env.ADMIN_KEY)),'denied',403)
        return reply(await admin(c,input))
      }
      if (!['/pass','/buy','/settle','/keep','/back','/recover'].includes(path)) shape(input,[])
    }
    check(Object.hasOwn(routes,route),'route',404)
    if (path === '/buy') {
      shape(input,['item'])
      check(c.config.items.some(item => item.id === input.item),'item')
    }
    a = await identify(c,request,path)
    if (a) await limit(c.env.SESSION_LIMIT,a.session)
    else if (path === '/recover') a = {}
    else check(path === '/me' || path === '/pass','session',401)
    return reply(await routes[route](c,a,input))
  } catch (e) {
    if (!(e instanceof Problem) || e.status >= 500) report(label,e)
    if (e instanceof Problem) return reply({code:e.code},e.status)
    return reply({code:'internal'},500)
  }
}

function bindings(env) {
  return {db:env.DB,env,now:Date.now,fetch,random:n => crypto.getRandomValues(new Uint8Array(n))}
}
export default {
  fetch: (request,env) => handle(request,bindings(env)),
  async scheduled(event,env) {
    try {
      const c = context(bindings(env),config)
      await Promise.all([drain(c),sweep(c)])
    } catch (error) {
      report('cron',error)
      throw new Error('cron')
    }
  }
}
