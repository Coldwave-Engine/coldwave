import { DatabaseSync } from 'node:sqlite'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'

registerHooks({ load(url,context,next) {
  if (!url.endsWith('/shop.toml')) return next(url,context)
  return {format:'module',shortCircuit:true,source:'export default '+JSON.stringify(readFileSync(new URL(url),'utf8'))}
}})

export function database() {
  const sql = new DatabaseSync(':memory:')
  sql.exec(readFileSync(new URL('../server/schema.sql',import.meta.url),'utf8'))
  function prepare(query, params = []) {
    const statement = sql.prepare(query)
    return {
      bind:(...values) => prepare(query,values),
      first:async () => statement.get(...params) ?? null,
      run:async () => ({meta:statement.run(...params)}),
      all:async () => ({results:statement.all(...params)}),
      execute:() => ({results:statement.all(...params)})
    }
  }
  async function batch(statements) {
    sql.exec('BEGIN')
    try {
      const result = statements.map(s => s.execute())
      sql.exec('COMMIT')
      return result
    } catch (e) { sql.exec('ROLLBACK'); throw e }
  }
  return {prepare,batch,sql}
}
