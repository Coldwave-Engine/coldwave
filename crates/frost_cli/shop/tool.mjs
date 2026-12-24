import { readFileSync } from 'node:fs'
import { parse } from './server/core.js'
const {origin} = parse(readFileSync(new URL('./shop.toml',import.meta.url),'utf8'))
const [action,player,item] = process.argv.slice(2)
if (!action || !process.env.ADMIN_KEY) {
  console.error('Set ADMIN_KEY in the environment. Use sales | settle ORDER give|close | trouble | dead | items PLAYER | grant PLAYER ITEM | take PLAYER ITEM')
  process.exit(1)
}
const res = await fetch(origin+'/shop/api/admin',{method:'POST',redirect:'manual',
  headers:{Origin:origin,Authorization:'Bearer '+process.env.ADMIN_KEY,'Content-Type':'application/json'},
  body:JSON.stringify(action === 'settle' ? {action,order:player,decision:item} : {action,player,item})})
console.table(await res.json())
if (!res.ok) process.exitCode = 1
