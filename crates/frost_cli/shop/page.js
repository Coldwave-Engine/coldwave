// The game owns presentation. All failures resolve to {code}.
let cached, inventory, version, generation = 0
function changed() {
  inventory = cached = undefined
  generation++
  shop.dispatchEvent(new Event('change'))
}
let channel
try {
  channel = new window.BroadcastChannel('shop')
  channel.onmessage = changed
} catch { /* Storage partitioning or browser support may prevent tab updates. */ }
function event() {
  changed()
  channel?.postMessage('change')
}
const encode = value => btoa(String.fromCharCode(...new Uint8Array(value)))
  .replaceAll('+','-').replaceAll('/','_').replace(/=+$/, '')
const decode = value => Uint8Array.from(atob(value.replaceAll('-','+').replaceAll('_','/')), c => c.charCodeAt(0))
const available = () => !!(globalThis.PublicKeyCredential && navigator.credentials?.create && navigator.credentials?.get)

async function call(path, body, signal) {
  const res = await fetch('/shop/api/'+path,body === undefined ? {} : {
    method:'POST',signal,headers:{'Content-Type':'application/json'},body:JSON.stringify(body)
  })
  const value = await res.json()
  if (!res.ok) throw new Error(value.code)
  return value
}
async function credential(kind) {
  if (!available()) return {code:'no_passkeys'}
  const keep = kind === 'keep', publicKey = await call(kind+'/start',{})
  publicKey.challenge = decode(publicKey.challenge)
  if (keep) {
    publicKey.user.id = decode(publicKey.user.id)
    for (const key of publicKey.excludeCredentials) key.id = decode(key.id)
  }
  const key = await navigator.credentials[keep ? 'create' : 'get']({publicKey})
  const r = key.response
  return call(kind,{ id:encode(key.rawId),client:encode(r.clientDataJSON),...(keep ?
    {attestation:encode(r.attestationObject)} :
    {auth:encode(r.authenticatorData),signature:encode(r.signature),user:encode(r.userHandle)}) })
}

async function returning() {
  const query = new URLSearchParams(location.search)
  const order = query.get('shop_return') || query.get('shop_cancel')
  if (!order) return
  const key = 'shop:'+order, saved = sessionStorage.getItem(key)
  try {
    if (query.has('shop_return')) await call('settle',{order})
  } finally {
    sessionStorage.removeItem(key)
    if (saved && new URL(saved).origin === location.origin) location.replace(saved)
    else history.replaceState(null,'',location.pathname)
    event()
  }
}

// Share the first write between taps. Verify the cookie before opening Checkout.
let first, starting
async function start() {
  const guest = await call('start',{})
  if (guest.player !== (await call('me')).player) throw new Error('cookies')
}

function run(action, notify = true, needsSession = false) {
  return async (...args) => {
    try {
      first ??= Promise.resolve().then(returning).catch(error => { first = null; throw error })
      await first
      if (needsSession) {
        starting ??= start().finally(() => { starting = null })
        await starting
      }
      const result = await action(...args)
      if (notify && !result.code) event()
      return result
    } catch (e) {
      return {code:e.name === 'NotAllowedError' ? 'cancelled' :
        e.name === 'NotSupportedError' ? 'no_passkeys' :
        e.name === 'Error' && /^[a-z_]+$/.test(e.message) ? e.message : 'unavailable'}
    }
  }
}

// The relay token is opaque. A failed or slow shop must never block joining.
async function pass(running = version,room) {
  if (inventory === null) return null
  const current = generation
  const controller = new AbortController()
  let timer
  try {
    if (cached?.expires*1000 > Date.now()+30000 && cached.running === running && cached.room === room)
      return cached.token
    const timeout = new Promise(resolve => {
      timer = setTimeout(() => { controller.abort(); resolve(null) },2000)
    })
    const next = await Promise.race([call('pass',{version:running,room},controller.signal),timeout])
    if (current === generation && next?.token === null) inventory = null
    if (current !== generation || !Number.isSafeInteger(next?.expires) ||
      next.expires*1000 <= Date.now() || typeof next.token !== 'string' || !next.token) return null
    cached = {...next,running,room}
    return next.token
  } catch { return null }
  finally { clearTimeout(timer) }
}

async function leave() {
  const {rpId,credentials} = await call('leave',{})
  for (const credentialId of credentials) {
    try { await globalThis.PublicKeyCredential?.signalUnknownCredential?.({rpId,credentialId}) }
    catch { /* The account is already gone. */ }
  }
  return {left:true}
}

export const shop = Object.assign(new EventTarget(),{
  me:run(async () => {
    const current = await call('me')
    version ??= current.version
    const snapshot = current.player ? JSON.stringify([current.player,current.items]) : null
    if (snapshot !== inventory) { cached = undefined; generation++; inventory = snapshot }
    return {...current,passkeys:available()}
  },false),
  keep:run(codeOnly => codeOnly === true ? call('code',{}) : credential('keep')),
  back:run(() => credential('back')),
  recover:run(code => call('recover',{code})),
  leave:run(leave), pass,
  mine:run(() => call('mine'),false),
  async buy(item) {
    let tab
    try { tab = window === top ? window : window.open('about:blank','_blank') }
    catch { return {code:'popup'} }
    if (!tab) return {code:'popup'}
    const result = await run(async () => {
      const {order,url} = await call('buy',{item})
      tab.sessionStorage.setItem('shop:'+order,location.href)
      if (tab !== window) tab.opener = null
      tab.location.assign(url)
      return {order}
    },false,true)()
    if (result.code && tab !== window) tab.close()
    return result
  }
})
