import { b64, check, digest, guard } from './core.js'
import { enqueue } from './hooks.js'

const day = 86400000, lifetime = 400 * day
const alphabet = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
const recoveryCode = c => Array.from(c.random(26),b => alphabet[b & 31]).join('')
const display = code => code.match(/.{1,5}/g).join('-')

const span = temporary => temporary ? 2*day : lifetime
function session(c, player, token, temporary = false) {
  return c.q('INSERT INTO sessions VALUES(?,?,?,?)',token,player,c.now()+span(temporary),Number(temporary))
}
export const cookie = (token,temporary) => `__Host-shop=${token}; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age=${token ? span(temporary)/1000 : 0}`

/** @param {import('./core.js').Context} c @param {Request} request @returns {Promise<Player|null>} */
export async function identify(c, request, path) {
  const match = /(?:^|;\s*)__Host-shop=([\w-]{43})(?:;|$)/.exec(request.headers.get('Cookie') || '')
  if (match) {
    const row = await c.q(`SELECT player AS id,hash AS session,expires,temporary,recovery IS NOT NULL AS kept,
      EXISTS(SELECT 1 FROM grants WHERE player=players.id) OR EXISTS(SELECT 1 FROM orders WHERE player=players.id) AS active
      FROM sessions JOIN players ON player=id WHERE hash=? AND expires>?`,await digest(match[1]),c.now()).first()
    if (row) {
      if (row.temporary && !row.kept && !row.active && path !== '/buy')
        return {...row,original:match[1]}
      if (row.expires <= c.now()+lifetime-day) {
        const renewed = await c.q('UPDATE sessions SET temporary=0,expires=? WHERE hash=? AND expires=? RETURNING hash',
          c.now()+lifetime,row.session,row.expires).first()
        if (renewed) { row.token = match[1]; row.temporary = 0 }
      }
      return row
    }
  }
  if (!['/start','/keep/start','/back/start','/code','/buy'].includes(path)) return null
  const temporary = path === '/back/start'
  const id = b64(c.random(16)), token = b64(c.random(32)), key = await digest(token)
  await c.db.batch([c.q('INSERT INTO players(id) VALUES(?)',id),session(c,id,key,temporary)])
  return { id, session:key, kept:0, token, temporary }
}

/** @param {import('./core.js').Context} c @param {import('./core.js').Player} a */
export async function me(c, a) {
  if (!a) return {player:null,kept:false,items:[],atRisk:false}
  const {results} = await c.q('SELECT item FROM owned WHERE player=? ORDER BY item',a.id).all()
  return { player:a.id, kept:!!a.kept, atRisk:!a.kept && results.length>0, items:results.map(r => r.item) }
}

export async function keep(c, a, credential) {
  const code = recoveryCode(c), writes = []
  if (!a.kept) writes.push(c.q('UPDATE players SET recovery=? WHERE id=? AND recovery IS NULL',
    await digest(code),a.id),guard(c),...enqueue(c,'kept',a.id))
  else check(credential,'already_kept')
  if (credential) writes.push(c.q('INSERT INTO credentials(id,player,public,counter) VALUES(?,?,?,?)',
    credential.id,a.id,credential.point,credential.counter))
  if (a.temporary) writes.push(c.q('UPDATE sessions SET temporary=0,expires=? WHERE hash=?',c.now()+lifetime,a.session))
  await c.db.batch(writes)
  if (a.temporary) { a.token = a.original; a.temporary = false }
  return a.kept ? {kept:true} : {kept:true,recovery:display(code)}
}

// Rotate the cookie on login. Only an unclaimed guest can be absorbed.
/** @param {import('./core.js').Context} c @param {import('./core.js').Player} a @param {string|null} player @param {string} [recovery] */
export async function login(c, a, player, recovery) {
  const token = b64(c.random(32)), writes = a.id ? [
    c.q('DELETE FROM sessions WHERE hash=? AND player=?',a.session,a.id),guard(c)] : []
  let code, old
  if (recovery) {
    const clean = recovery.replace(/[ -]/g,'').toUpperCase()
    const modern = clean.length === 26 && [...clean].every(ch => alphabet.includes(ch))
    // Preserve previously issued, case-sensitive recovery codes until first use.
    check(modern || /^[\w-]{32}$/.test(recovery),'recovery')
    old = await digest(modern ? clean : recovery)
    player = (await c.q('SELECT id FROM players WHERE recovery=?',old).first())?.id
    check(player,'recovery')
    code = recoveryCode(c)
    writes.push(c.q('UPDATE players SET recovery=? WHERE id=? AND recovery=?',await digest(code),player,old),
      guard(c),c.q('DELETE FROM sessions WHERE player=?',player))
  }
  if (a.id && !a.kept && player !== a.id) writes.push(
    c.q('UPDATE orders SET player=? WHERE player=?',player,a.id),
    c.q('INSERT OR IGNORE INTO grants SELECT ?,item FROM grants WHERE player=?',player,a.id),
    c.q('DELETE FROM players WHERE id=? AND recovery IS NULL',a.id),guard(c))
  try { await c.db.batch([...writes,session(c,player,await digest(token))]) }
  catch (error) {
    if (old && !await c.q('SELECT id FROM players WHERE recovery=?',old).first()) check(false,'recovery')
    throw error
  }
  a.token = token
  a.temporary = false
  return { player, kept:true, recovery:code && display(code) }
}

export async function leave(c, a) {
  const [keys] = await c.db.batch([c.q('SELECT id FROM credentials WHERE player=?',a.id),
    c.q('DELETE FROM players WHERE id=?',a.id),guard(c),...enqueue(c,'left',a.id)])
  a.token = ''
  return { left:true, rpId:c.config.rp, credentials:keys.results.map(k => k.id) }
}

export async function mine(c, a) {
  const queries = {
    player:'SELECT * FROM players WHERE id=?', sessions:'SELECT * FROM sessions WHERE player=?',
    challenges:'SELECT * FROM challenges WHERE session IN (SELECT hash FROM sessions WHERE player=?)',
    credentials:'SELECT * FROM credentials WHERE player=?', grants:'SELECT * FROM grants WHERE player=?',
    decisions:'SELECT * FROM decisions WHERE order_id IN (SELECT id FROM orders WHERE player=?)',
    orders:'SELECT * FROM orders WHERE player=?', outbox:'SELECT * FROM outbox WHERE player=?',
    refunds:'SELECT * FROM refunds WHERE intent IN (SELECT intent FROM orders WHERE player=?)',
    disputes:'SELECT * FROM disputes WHERE intent IN (SELECT intent FROM orders WHERE player=?)'
  }
  const rows = await c.db.batch(Object.values(queries).map(sql => c.q(sql,a.id)))
  return Object.fromEntries(Object.keys(queries).map((k,i) => [k,rows[i].results]))
}
