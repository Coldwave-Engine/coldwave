// Disposable preview only. No disk database, external fetch or production credentials.
import { createServer } from 'node:http'
import { readFileSync } from 'node:fs'
import { extname,resolve,sep } from 'node:path'
import { pathToFileURL } from 'node:url'
import { setup,handle } from './test/fake.js'
import { parse } from './server/core.js'

const host = 'localhost:'+(process.env.PORT ?? 8787), origin = 'http://'+host
const types = {'.html':'text/html','.js':'text/javascript','.wasm':'application/wasm','.json':'application/json',
  '.webmanifest':'application/manifest+json','.png':'image/png'}
/** A file of the exported game, and nothing beside its folder. */
function exported(folder,pathname) {
  const file = resolve(folder,'.'+decodeURIComponent(pathname === '/' ? '/index.html' : pathname))
  if (!file.startsWith(resolve(folder)+sep)) return null
  try { return new Response(readFileSync(file),{headers:{'Content-Type':types[extname(file)] ?? 'application/octet-stream'}}) }
  catch { return null }
}
export async function preview(folder,tokenKey) {
  const {items,seller,title,game,version} = parse(readFileSync(new URL('./shop.toml',import.meta.url),'utf8'))
  const {c,pay,payments} = await setup({items,seller,title,game,version,origin})
  if (tokenKey) c.env.TOKEN_KEY = tokenKey
  return async request => {
    const {pathname} = new URL(request.url)
    const file = folder && request.method === 'GET' && !pathname.startsWith('/shop/api/') && exported(folder,pathname)
    if (file) return file
    if (request.method === 'GET' && pathname === '/') return new Response(`<!doctype html>
      <title>Shop preview</title><p>Local preview. Open the console and try <code>await shop.me()</code>.</p>
      <script type="module">import {shop} from '/shop/page.js'; window.shop = shop; shop.me()</script>`,
      {headers:{'Content-Type':'text/html'}})
    if (pathname === '/shop/page.js') return new Response(readFileSync(new URL('./page.js',import.meta.url)),
      {headers:{'Content-Type':'text/javascript'}})
    const result = await handle(request,c,c.config)
    if (pathname !== '/shop/api/buy' || !result.ok) return result
    const {order} = await result.json()
    if (!payments.has(order)) throw Error()
    pay(order)
    return Response.json({order,url:origin+'/?shop_return='+order},{headers:result.headers})
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const serve = await preview(process.argv[2],process.env.TOKEN_KEY?.trim())
  createServer(async (req,res) => {
    try {
      if (req.headers.host !== host || !req.url.startsWith('/')) throw Error()
      const response = await serve(new Request(origin+req.url,{method:req.method,headers:req.headers,
        body:req.method === 'POST' ? req : undefined,duplex:'half'}))
      res.writeHead(response.status,Object.fromEntries(response.headers))
      res.end(new Uint8Array(await response.arrayBuffer()))
    } catch { res.writeHead(400).end() }
  }).listen(Number(process.env.PORT ?? 8787),'127.0.0.1',() => console.log(origin))
}
