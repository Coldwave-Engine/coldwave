// Independent Node reader for the browser proof and offline integration tests.
import assert from 'node:assert/strict'
import { createHmac } from 'node:crypto'

export function inspectToken(token,key) {
  assert.match(token,/^(?:[0-9a-f]{2}){51,498}$/)
  const data = Buffer.from(token,'hex'), body = data.subarray(0,-32)
  assert.deepEqual(createHmac('sha256',Buffer.from(key,'hex')).update(body).digest(),data.subarray(-32))
  assert.equal(body[0],2)
  const expires = Number(body.readBigUInt64LE(1)), room = body.subarray(9,15)
  let at = 15
  function text(max) {
    const length = body[at++]
    assert.ok(length <= max)
    const value = body.toString('utf8',at,at+length)
    at += length
    return value
  }
  const game = text(128), user = text(64), count = body[at++], owned = []
  assert.ok(game && count <= 128 && body.length === at+count*2)
  for (; at<body.length; at+=2) {
    const n = body.readUInt16LE(at)
    assert.ok(n > (owned.at(-1) || 0))
    owned.push(n)
  }
  return {expires,room:room.every(n=>n===0) ? null : room.toString('ascii'),game,user,owned}
}
