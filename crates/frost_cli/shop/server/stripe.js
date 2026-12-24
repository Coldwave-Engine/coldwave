import { check } from './core.js'

export const version = '2026-12-16.endive'
const endpoint = 'https://api.stripe.com/v1/checkout/sessions'

/** @param {import('./core.js').Context} c @param {import('./core.js').Item} item @param {string} id */
export function checkout(c, item, id) {
  const {origin,seller} = c.config, line = 'line_items[0][price_data]'
  const form = new URLSearchParams({
    mode:'payment', 'adaptive_pricing[enabled]':'false', client_reference_id:id, 'metadata[order]':id,
    success_url:origin+'/?shop_return='+id, cancel_url:origin+'/?shop_cancel='+id,
    'line_items[0][quantity]':'1', [line+'[currency]']:item.currency,
    [line+'[unit_amount]']:String(item.price), [line+'[product_data][name]']:item.name,
    [line+'[product_data][tax_code]']:item.tax_code, [line+'[product_data][images][0]']:item.picture,
    [line+'[tax_behavior]']:'inclusive'
  })
  if (seller === 'stripe') form.set('managed_payments[enabled]','true')
  return form.toString()
}

/** @param {import('./core.js').Context} c @param {import('./core.js').Order} order */
export async function stripe(c, order) {
  const create = !order.session
  const headers = { Authorization:'Bearer '+c.env.STRIPE_KEY, 'Stripe-Version':version }
  if (create) {
    // Stripe may forget an idempotency key after 24 hours.
    check(c.now()-order.created < 23*3600000,'expired',409)
    headers['Idempotency-Key'] = order.id
    headers['Content-Type'] = 'application/x-www-form-urlencoded'
  }
  let response
  try {
    response = await c.fetch(create ? endpoint : endpoint+'/'+encodeURIComponent(order.session), {
      method:create ? 'POST':'GET', headers, body:create ? order.checkout : undefined,
      redirect:'manual', signal:AbortSignal.timeout(8000)
    })
  } catch { check(false,'stripe',502) }
  check(response.ok,'stripe',502)
  const s = await response.json()
  check(typeof s?.id === 'string' && s.id && s.livemode === c.config.live,'stripe',502)
  if (s.payment_status === 'paid' && !create) return s
  check(s.client_reference_id === order.id && s.metadata?.order === order.id,'stripe',502)
  if (create) {
    const saved = await c.q(`UPDATE orders SET session=?,checkout=NULL
      WHERE id=? AND state='open' AND (session IS NULL OR session=?) RETURNING session`,s.id,order.id,s.id).first()
    check(saved,'session',409)
    order.session = s.id
  }
  check(s.id === order.session,'session',409)
  return s
}
