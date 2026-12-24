import { bytes, check, gameVersion, join, shape } from './core.js'

const hex = data => Array.from(data,n => n.toString(16).padStart(2,'0')).join('')
async function mac(secret,data) {
  check(typeof secret === 'string' && /^[a-f0-9]{64}$/i.test(secret),'configuration',503)
  const raw = Uint8Array.from(secret.match(/../g),pair => parseInt(pair,16))
  const key = await crypto.subtle.importKey('raw',raw,{name:'HMAC',hash:'SHA-256'},false,['sign'])
  return new Uint8Array(await crypto.subtle.sign('HMAC',key,data))
}

/** @param {string} key @param {{expires:number|bigint,room?:string,game:string,user:string,owned:number[]}} fields */
export async function connectToken(key,{expires,room,game,user,owned}) {
  check(typeof game === 'string' && typeof user === 'string' && Array.isArray(owned))
  const g = bytes(game), u = bytes(user), items = [...new Set(owned)].sort((a,b)=>a-b)
  check(g.length && g.length <= 128 && u.length <= 64 && items.length <= 128,'token_size')
  check(items.every(n => Number.isInteger(n) && n >= 1 && n <= 65535),'item_number')
  check(room == null || typeof room === 'string' && /^[A-Z0-9]{6}$/.test(room),'room')
  check((Number.isSafeInteger(expires) || typeof expires === 'bigint') && expires >= 0 && expires < 2n**64n)
  const body = new Uint8Array(18+g.length+u.length+2*items.length), view = new DataView(body.buffer)
  body[0] = 2
  view.setBigUint64(1,BigInt(expires),true)
  if (room) body.set(bytes(room),9)
  let at = 15
  for (const value of [g,u]) {
    body[at++] = value.length
    body.set(value,at)
    at += value.length
  }
  body[at++] = items.length
  for (const n of items) { view.setUint16(at,n,true); at += 2 }
  return hex(join(body,await mac(key,body)))
}

// Keep retired numbers reserved in D1. A conflicting deployment fails atomically.
const registered = new WeakMap()
export async function registerItems(c) {
  const pairs = JSON.stringify(c.config.items.map(i => [i.id,i.number]))
  if (registered.get(c.db) === pairs) return
  await c.q(`INSERT INTO item_numbers(item,number)
    SELECT json_extract(value,'$[0]'),json_extract(value,'$[1]') FROM json_each(?) WHERE true
    ON CONFLICT(item) DO UPDATE SET number=NULL WHERE number<>excluded.number`,pairs).run()
  registered.set(c.db,pairs)
}

export async function pass(c,a,body) {
  shape(body,['version','room'].filter(k => Object.hasOwn(body,k)))
  const game = gameVersion(c.config.game,body.version ?? c.config.version)
  if (!a) return {token:null}
  await registerItems(c)
  const {results} = await c.q(`SELECT number FROM owned LEFT JOIN item_numbers USING(item)
    WHERE player=? LIMIT 129`,a.id).all()
  const owned = results.map(row => row.number)
  const user = hex((await mac(c.env.USER_KEY,bytes(a.id))).slice(0,16))
  const expires = Math.floor(c.now()/1000)+600
  const token = await connectToken(c.env.TOKEN_KEY,{expires,game,room:body.room,user,owned})
  return {token,expires}
}
