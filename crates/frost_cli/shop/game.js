// Puts the shop in the game's page (`[web] script`, or an import of the script named there).
// The game's own from here on: it says what the page tells the game, and when.
import { shop } from './page.js'

const within = (promise,ms) => Promise.race([promise,new Promise(done => setTimeout(done,ms))])
// The pass says who plays and what they own. No answer from the shop: play without one.
async function hand() {
  await within(shop.me(),2000)
  const pass = await shop.pass()
  if (pass) frost.say('token',pass)
}
// A tap in the game says buy. This tab goes to Checkout and comes back to the same room.
frost.on('buy',async said => {
  const { code } = await shop.buy(said.item)
  if (code) frost.say('shop',{ code })
})
await hand()
frost.say('play')
// Bought in another tab or merged by a login: the match hears it too.
shop.addEventListener('change',hand)
