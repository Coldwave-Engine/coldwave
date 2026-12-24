import { b64, bytes, hash, join, un64 } from '../server/core.js'

function der(raw) {
  function int(b) {
    while (!b[0] && b.length > 1) b = b.slice(1)
    if (b[0] >= 128) b = [0,...b]
    return [2,b.length,...b]
  }
  const value = [...int(raw.slice(0,32)),...int(raw.slice(32))]
  return new Uint8Array([48,value.length,...value])
}
const text = s => [96+s.length,...bytes(s)]
export async function authenticator(c) {
  const pair = await crypto.subtle.generateKey({name:'ECDSA',namedCurve:'P-256'},true,['sign','verify'])
  const pub = new Uint8Array(await crypto.subtle.exportKey('raw',pair.publicKey))
  const id = crypto.getRandomValues(new Uint8Array(16))
  let user
  async function answer(options, overrides={}) {
    const create = !!options.user
    if (create) user = options.user.id
    const {flags=create ? 69 : 5, count=1, rp=c.config.rp, fmt='none', alg=38} = overrides
    const client = bytes(JSON.stringify({type:create ? 'webauthn.create':'webauthn.get',
      origin:c.config.origin,challenge:options.challenge,...overrides.client}))
    const counter = new Uint8Array(4)
    new DataView(counter.buffer).setUint32(0,count)
    const data = [...await hash(bytes(rp)),flags,...counter]
    const base = {id:b64(id),client:b64(client)}
    if (create) {
      const key = [165,1,2,3,alg,32,1,33,88,32,...pub.slice(1,33),34,88,32,...pub.slice(33)]
      const auth = [...data,...new Uint8Array(16),0,id.length,...id,...(overrides.key?.(key) ?? key),...overrides.extra ?? []]
      const obj = [163,...text('fmt'),...text(fmt),...text('attStmt'),...(overrides.statement ?? [160]),...text('authData'),88,auth.length,...auth]
      return {...base,attestation:b64(obj)}
    }
    data.push(...overrides.extra ?? [])
    const signed = join(data,await hash(client))
    const signature = await crypto.subtle.sign({name:'ECDSA',hash:'SHA-256'},pair.privateKey,signed)
    return {...base,auth:b64(data),signature:b64(der(new Uint8Array(signature))),user}
  }
  return {
    create:async (b,o) => answer(await b.ok('/keep/start',{}),o),
    get:async (b,o) => answer(await b.ok('/back/start',{}),o),
    tamper:s => { const data = un64(s); data[data.length-1] ^= 1; return b64(data) }
  }
}
