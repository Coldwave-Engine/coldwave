import { bytes, check, json, join } from './core.js'

export async function sign(secret, time, data) {
  check(secret,'configuration',503)
  const key = await crypto.subtle.importKey('raw',bytes(secret),{name:'HMAC',hash:'SHA-256'},false,['sign'])
  const mac = await crypto.subtle.sign('HMAC',key,join(bytes(time+'.'),data))
  return Array.from(new Uint8Array(mac), b => b.toString(16).padStart(2,'0')).join('')
}

/** @param {import('./core.js').Context} c @param {string|null} header @param {Uint8Array} raw */
export async function authenticate(c, header, raw) {
  const fields = (header || '').split(',').map(s => s.trim())
  const times = fields.filter(s => s.startsWith('t='))
  const t = times[0]?.slice(2)
  check(times.length === 1 && /^\d{1,12}$/.test(t) && Math.abs(Math.floor(c.now()/1000)-Number(t)) <= 300,'signature')
  check(c.env.STRIPE_HOOK_SECRET,'configuration',503)
  const key = await crypto.subtle.importKey('raw',bytes(c.env.STRIPE_HOOK_SECRET),
    {name:'HMAC',hash:'SHA-256'},false,['verify'])
  const data = join(bytes(t+'.'),raw)
  for (const field of fields) {
    if (!/^v1=[0-9a-f]{64}$/i.test(field)) continue
    const mac = Uint8Array.from(field.slice(3).match(/../g), h => parseInt(h,16))
    if (await crypto.subtle.verify('HMAC',key,mac,data)) return json(raw)
  }
  check(false,'signature')
}

export function enqueue(c, kind, player) {
  const t = c.now()
  return c.config.hooks[kind] ? [c.q('INSERT INTO outbox(kind,player,created,due) VALUES(?,?,?,?)',kind,player,t,t)] : []
}

// Read transitions inside the settlement batch, before updating orders.state.
export function transitions(c, field, value) {
  const t = c.now()
  return ['bought','returned'].filter(k => c.config.hooks[k]).map(k =>
    c.q(`INSERT INTO outbox(kind,player,item,created,due)
      SELECT ?,player,item,?,? FROM outcomes WHERE ${field}=? AND live=? AND player IS NOT NULL AND revoked=0
      AND (next='paid')=? AND (state='paid')<>?`,k,t,t,value,Number(c.config.live),Number(k==='bought'),Number(k==='bought')))
}

async function deliver(c, row) {
  const {id,kind,player,item,created,attempts} = row, now = c.now()
  const url = c.config.hooks[kind], end = created+259200000
  if (!url || now >= end) return c.q('UPDATE outbox SET dead=1 WHERE id=?',id).run()
  const claim = await c.q(`UPDATE outbox SET due=?,attempts=attempts+1
    WHERE id=? AND due<=? AND dead=0 RETURNING id`,now+60000,id,now).first()
  if (!claim) return
  const body = JSON.stringify({id,kind,player,item,created}), t = Math.floor(now/1000)
  const mac = await sign(c.env.HOOK_SECRET,t,bytes(body))
  try {
    const res = await c.fetch(url,{method:'POST',body,redirect:'manual',signal:AbortSignal.timeout(5000),
      headers:{'Content-Type':'application/json','Shop-Signature':`t=${t},v1=${mac}`}})
    await res.body?.cancel()
    if (res.ok) return c.q('DELETE FROM outbox WHERE id=?',id).run()
  } catch { /* Retry without recording receiver data. */ }
  const delay = Math.min(21600000,60000 * 2**attempts)
  await c.q('UPDATE outbox SET due=? WHERE id=?',Math.min(now+delay,end),id).run()
}

export async function drain(c) {
  const rows = await c.q('SELECT * FROM outbox WHERE dead=0 AND due<=? ORDER BY due LIMIT 20',c.now()).all()
  await Promise.all(rows.results.map(row => deliver(c,row)))
}
