/**
 * @typedef {{id:string,number:number,name:string,price:number,currency:string,tax_code:string,picture:string}} Item
 * @typedef {{title:string,game:string,version:string,origin:string, rp:string, live:boolean, local:boolean, seller:'stripe'|'me',
 *   items:Item[], hooks:Record<string,string>}} Config
 * @typedef {{id:string,session:string,kept:number,token?:string,temporary?:boolean|number,original?:string}} Player
 * @typedef {{id:string,player:string|null,item:string,price:number,currency:string,
 *   live:number,created:number,session:string|null,intent:string|null,checkout:string|null}} Order
 * @typedef {{bind:(...args:any[])=>Statement,first:()=>Promise<any>,run:()=>Promise<any>,
 *   all:()=>Promise<{results:any[]}>}} Statement
 * @typedef {{prepare:(sql:string)=>Statement,batch:(sql:Statement[])=>Promise<{results:any[]}[]>}} Database
 * @typedef {{db:Database,now:()=>number,random:(n:number)=>Uint8Array,fetch:typeof fetch,
 *   env:Record<string,any>}} Dependencies
 * @typedef {Dependencies & {config:Config,q:(sql:string,...args:any[])=>Statement}} Context
 */
export const bytes = s => new TextEncoder().encode(s)
export function decode(b) {
  try { return new TextDecoder('utf-8', {fatal:true}).decode(b) }
  catch { check(false) }
}
export function json(b) {
  const text = decode(b)
  try { return JSON.parse(text) } catch { check(false) }
}
export const join = (a, b) => new Uint8Array([...a, ...b])
export const hash = data => crypto.subtle.digest('SHA-256', data).then(b => new Uint8Array(b))
export const b64 = b => btoa(String.fromCharCode(...b)).replaceAll('+','-').replaceAll('/','_').replace(/=+$/, '')
export class Problem extends Error {}
export function check(ok, code = 'invalid', status = 400) {
  if (!ok) throw Object.assign(new Problem(code), { code, status })
}
export function report(route,error) {
  const code = error instanceof Problem ? error.code : 'internal'
  const name = [TypeError,RangeError,SyntaxError,ReferenceError,Problem].find(t => error instanceof t)?.name || 'Error'
  const frame = String(error?.stack || '').split('\n').find(line => /^\s+at /.test(line))
  const place = frame?.match(/(?:worker|orders|players|hooks|core|stripe|passkeys|tokens|index|proof)\.js:\d+:\d+/)?.[0] ||
    frame?.match(/:\d+:\d+\)?$/)?.[0] || 'unknown'
  console.error({route,code,name,place})
}
export function un64(s, max = 8192) {
  check(typeof s === 'string' && s.length > 0 && s.length <= max && s.length%4 !== 1 && /^[\w-]+$/.test(s))
  const b = Uint8Array.from(atob(s.replaceAll('-','+').replaceAll('_','/')), c => c.charCodeAt(0))
  check(b64(b) === s)
  return b
}
export function shape(o, keys) {
  check(o && o.constructor === Object && Object.keys(o).length === keys.length &&
    keys.every(k => Object.hasOwn(o,k) && typeof o[k] === 'string' && o[k].length > 0))
}
export function equal(a,b) {
  if (a.length !== b.length) return false
  let diff = 0
  for (let i=0; i<a.length; i++) diff |= a[i] ^ b[i]
  return diff === 0
}
export const digest = async s => b64(await hash(bytes(s)))
export const guard = c => c.q('INSERT INTO guards(ok) VALUES(changes()=1)')

export function gameVersion(id,version) {
  check(typeof version === 'string' && /^[^@\p{C}\p{Zl}\p{Zp}]+$/u.test(version) &&
    bytes(version).length <= 64 && bytes(id+'@'+version).length <= 128,'version')
  return id+'@'+version
}

// A small TOML subset. Reject unsupported syntax and unknown fields.
export function parse(text) {
  const root = {}, hooks = {}, items = []
  let table = root
  for (const raw of text.split('\n')) {
    const line = raw.trim()
    if (!line || line.startsWith('#')) continue
    if (line === '[hooks]' && table === root) table = hooks
    else if (line === '[[items]]') items.push(table = {})
    else {
      const match = /^(\w+)\s*=\s*("(?:[^"\\]|\\.)*"|true|false|[1-9]\d*)$/.exec(line)
      check(match && !Object.hasOwn(table,match[1]) && match[1] !== '__proto__')
      table[match[1]] = JSON.parse(match[2])
    }
  }
  root.seller ??= 'stripe'
  root.title ??= 'Shop'
  root.version ??= '0'
  check(typeof root.game === 'string' && /^[A-Za-z0-9._-]+$/.test(root.game),'game')
  gameVersion(root.game,root.version)
  check(typeof root.title === 'string' && root.title.trim() && root.title.length <= 48)
  check(typeof root.live === 'boolean' && ['me','stripe'].includes(root.seller) && Object.keys(root).length === 6)
  const url = new URL(root.origin)
  const host = url.hostname.replace(/\.$/,'')
  const local = ['localhost','[::1]','0.0.0.0'].includes(host) || host.endsWith('.localhost') || /^127\./.test(host)
  check(url.origin === root.origin && (url.protocol === 'https:' || local && url.protocol === 'http:') && !(local && root.live))
  const https = s => {
    const u = new URL(s)
    return u.protocol === 'https:' && !u.username && !u.password
  }
  for (const [k,v] of Object.entries(hooks))
    check(['bought','returned','kept','left'].includes(k) && typeof v === 'string' && https(v))
  check(items.length && new Set(items.map(i => i.id)).size === items.length)
  const numbers = new Set()
  for (const {price,number,...item} of items) {
    check(Number.isInteger(number) && number >= 1 && number <= 65535 && !numbers.has(number),
      'Each item needs a unique number from 1 to 65535')
    numbers.add(number)
    shape(item, ['id','name','currency','tax_code','picture'])
    check(/^[a-z0-9-]{1,48}$/.test(item.id) && /^[a-z]{3}$/.test(item.currency) &&
      /^txcd_\d+$/.test(item.tax_code) && https(item.picture) && Number.isSafeInteger(price) && price <= 99999999)
  }
  return { ...root, hooks, items, rp: url.hostname, local }
}
/** @param {Dependencies} deps @param {Config} config @returns {Context} */
export function context(deps, config) {
  const {TOKEN_KEY,USER_KEY,STRIPE_KEY:key} = deps.env
  check([TOKEN_KEY,USER_KEY].every(k => typeof k === 'string' && /^[a-f0-9]{64}$/i.test(k)) &&
    TOKEN_KEY.toLowerCase() !== USER_KEY.toLowerCase(),'configuration',503)
  const mode = typeof key === 'string' && /^(?:sk|rk)_(live|test)_.+/.exec(key)
  check(!(config.live && config.local) && mode && mode[1] === (config.live ? 'live' : 'test'), 'configuration', 503)
  return { ...deps, config, q: (sql,...args) => {
    const statement = deps.db.prepare(sql)
    return args.length ? statement.bind(...args) : statement
  }}
}
