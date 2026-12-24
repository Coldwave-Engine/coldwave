import http from 'node:http'
import { randomBytes } from 'node:crypto'
import { copyFileSync, mkdirSync } from 'node:fs'

mkdirSync('public/shop',{recursive:true})
copyFileSync('../page.js','public/shop/page.js')
const secret = randomBytes(32).toString('hex'), all = new Map()
const TOKEN_KEY = randomBytes(32).toString('hex'), USER_KEY = randomBytes(32).toString('hex')
let offset = 0, fail = false
http.createServer(async (req,res) => {
  const url = new URL(req.url,'http://localhost')
  const send = (value,status=200) => {
    res.writeHead(status,{'Content-Type':'application/json'})
    res.end(JSON.stringify(value))
  }
  if (req.headers.host !== '127.0.0.1:8942' || req.headers.origin) return send({},403)
  if (url.pathname === '/state') return send({secret,offset,TOKEN_KEY,USER_KEY})
  if (url.pathname === '/advance') { offset += 86400000; return send({offset}) }
  if (url.pathname === '/fail') { fail = true; return send({}) }
  if (url.pathname === '/pay') {
    const s = all.get(url.searchParams.get('order'))
    if (!s) return send({},404)
    return send(Object.assign(s,{payment_status:'paid',status:'complete',payment_intent:'pi_'+s.id,url:null}))
  }
  if (req.method === 'POST') {
    let body = ''
    for await (const chunk of req) body += chunk
    const f = new URLSearchParams(body), order = req.headers['idempotency-key']
    if (fail) { fail = false; return send({order},503) }
    if (!all.has(order)) all.set(order,{
      id:'cs_test_'+order,object:'checkout.session',livemode:false,status:'open',payment_status:'unpaid',
      payment_intent:null,client_reference_id:f.get('client_reference_id'),metadata:{order:f.get('metadata[order]')},
      amount_total:Number(f.get('line_items[0][price_data][unit_amount]')),
      currency:f.get('line_items[0][price_data][currency]'),url:'https://checkout.stripe.com/c/pay/x'
    })
    return send(all.get(order))
  }
  const s = [...all.values()].find(s=>url.pathname.endsWith('/'+s.id))
  return s ? send(s) : send({},404)
}).listen(8942,'127.0.0.1')
