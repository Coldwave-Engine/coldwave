import { b64, bytes, check, decode, equal, hash, join, json, shape, un64 } from './core.js'

const algorithm = { name:'ECDSA', namedCurve:'P-256' }
const verifyKey = point => crypto.subtle.importKey('raw', point, algorithm, false, ['verify'])

// Bound nesting and collection sizes, and consume every byte even for ignored maps.
function cbor(data, extensions = false) {
  let i = 0
  function read(depth = 0) {
    check(depth < 8 && i < data.length)
    const head = data[i++], type = head >> 5, size = head & 31
    check(size <= 26)
    let n = size
    if (size >= 24) {
      const width = 2 ** (size-24)
      check(i+width <= data.length)
      n = 0
      for (let j=0; j<width; j++) n = n*256+data[i++]
      check(n >= [24,256,65536][size-24])
    }
    if (type === 7 && size >= 20 && size <= 22) return [false,true,null][size-20]
    if (type === 0) return n
    if (type === 1) return -1-n
    if (type === 2 || type === 3) {
      check(i+n <= data.length)
      const value = data.slice(i, i+=n)
      return type === 2 ? value : decode(value)
    }
    check(n <= 64)
    if (type === 4) return Array.from({length:n},() => read(depth+1))
    check(type === 5)
    const map = new Map()
    for (let j=0; j<n; j++) {
      const key = read(depth+1)
      check(!map.has(key) && (typeof key === 'number' || typeof key === 'string'))
      map.set(key, read(depth+1))
    }
    return map
  }
  const value = read()
  if (extensions) check(read() instanceof Map)
  check(i === data.length && value instanceof Map)
  return value
}

export function rawSignature(der) {
  check(der[0] === 48 && der[1] === der.length-2 && der.length <= 72)
  let i = 2
  function integer() {
    check(der[i++] === 2)
    const n = der[i++]
    check(n > 0 && n <= 33 && i+n <= der.length && der[i] < 128)
    if (der[i] === 0) check(n > 1 && der[i+1] >= 128)
    else check(n <= 32)
    const part = der.slice(i, i+=n)
    let value = 0n
    for (const byte of part) value = value * 256n + BigInt(byte)
    check(value > 0n && value < 0xffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551n)
    const out = new Uint8Array(32)
    out.set(part.slice(-32), Math.max(0,32-n))
    return out
  }
  const sig = join(integer(), integer())
  check(i === der.length)
  return sig
}

/** @param {import('./core.js').Context} c */
export async function begin(c, a, kind) {
  const challenge = b64(c.random(32)), rpId = c.config.rp
  await c.q('INSERT OR REPLACE INTO challenges VALUES(?,?,?,?)',a.session,challenge,kind,c.now()+300000).run()
  if (kind === 'get') return { challenge, rpId, userVerification:'required' }
  const {results} = await c.q('SELECT id FROM credentials WHERE player=?',a.id).all()
  const name = c.config.title+' player '+a.id.slice(0,6)
  return { challenge, rp:{ id:rpId, name:c.config.title },
    excludeCredentials:results.map(({id}) => ({type:'public-key',id})),
    user:{ id:a.id, name, displayName:name }, attestation:'none',
    pubKeyCredParams:[{type:'public-key',alg:-7}],
    authenticatorSelection:{ residentKey:'required', requireResidentKey:true, userVerification:'required' } }
}

export async function verify(c, a, body, kind) {
  const create = kind === 'create'
  shape(body, create ? ['id','client','attestation'] : ['id','client','auth','signature','user'])
  const client = un64(body.client), fields = json(client)
  check(fields?.type === 'webauthn.'+kind && fields.origin === c.config.origin &&
    (fields.crossOrigin === undefined || fields.crossOrigin === false) && typeof fields.challenge === 'string')
  check(await c.q(`DELETE FROM challenges WHERE session=? AND value=? AND kind=? AND expires>?
    RETURNING value`,a.session,fields.challenge,kind,c.now()).first(), 'challenge')
  let data
  if (create) {
    const obj = cbor(un64(body.attestation, 16000))
    check(obj.size === 3 && typeof obj.get('fmt') === 'string' && obj.get('fmt').length &&
      obj.get('attStmt') instanceof Map && obj.get('authData') instanceof Uint8Array)
    data = obj.get('authData')
  } else data = un64(body.auth)
  check(data.length >= (create ? 55 : 37))
  check(equal(data.slice(0,32),await hash(bytes(c.config.rp))))
  const flags = data[32]
  check((flags & 0x45) === (create ? 0x45 : 5) && (!(flags & 16) || flags & 8))
  const view = new DataView(data.buffer,data.byteOffset,data.length), counter = view.getUint32(33)
  if (create) {
    const n = view.getUint16(53)
    check(n > 0 && n <= 1023 && b64(data.slice(55,55+n)) === body.id)
    const key = cbor(data.slice(55+n),flags & 128), x = key.get(-2), y = key.get(-3)
    check(key.size === 5 && key.get(1) === 2 && key.get(3) === -7 && key.get(-1) === 1 &&
      x instanceof Uint8Array && y instanceof Uint8Array && x.length === 32 && y.length === 32)
    const point = join([4], join(x,y))
    try { await verifyKey(point) }
    catch (error) {
      if (error.name === 'DataError') check(false)
      throw error
    }
    return { id:body.id, point:b64(point), counter }
  }
  const row = await c.q('SELECT * FROM credentials WHERE id=? AND player=?',body.id,body.user).first()
  check(row)
  if (flags & 128) cbor(data.slice(37))
  else check(data.length === 37)
  const valid = await crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},await verifyKey(un64(row.public)),
    rawSignature(un64(body.signature,100)),join(data,await hash(client)))
  check(valid)
  const result = await c.q(`UPDATE credentials SET counter=? WHERE id=? AND player=?
    AND (counter<? OR counter=0 AND ?=0) RETURNING id`,counter,row.id,row.player,counter,counter).first()
  if (!result) {
    await c.q('UPDATE credentials SET warning=? WHERE id=?',c.now(),row.id).run()
    check(false,'counter')
  }
  return row.player
}
