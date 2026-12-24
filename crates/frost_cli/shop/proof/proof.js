// Local workerd only. The mock supplies disposable credentials and the test clock.
import { handle } from '../server/worker.js'
import { parse } from '../server/core.js'
import file from '../shop.toml'

const mock = 'http://127.0.0.1:8942'
const config = {...parse(file),origin:'http://localhost:8791',rp:'localhost',live:false,local:true,hooks:{}}
export default {
  async fetch(request,env) {
    if (new URL(request.url).origin !== config.origin) return new Response(null,{status:403})
    const {secret,offset,TOKEN_KEY,USER_KEY} = await (await fetch(mock+'/state')).json()
    return handle(request,{
      db:env.DB, env:{TOKEN_KEY,USER_KEY,STRIPE_KEY:'rk_test_'+secret,STRIPE_HOOK_SECRET:secret},
      now:()=>Date.now()+offset, random:n=>crypto.getRandomValues(new Uint8Array(n)),
      fetch:(url,init)=>fetch(mock+new URL(url).pathname,init)
    },config)
  }
}
