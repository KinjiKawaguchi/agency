import { expect, test } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The installed-app pieces, in a real browser against the built client under the node's security headers: the
// manifest and the worker are served as what they are, the worker takes control, and it keeps built files and nothing else.

test.beforeEach(async ({ request }) => {
  await resetNode(request, {})
})

test('serves the manifest and the icons it names, as what they are', async ({ page, request }) => {
  const manifest = await request.get('/manifest.webmanifest')
  expect(manifest.status()).toBe(200)
  expect(manifest.headers()['content-type']).toMatch(/json/)
  const body = (await manifest.json()) as { icons: Array<{ src: string }>; start_url: string }
  expect(body.start_url).toBe('/desk')
  for (const icon of body.icons) {
    const reply = await request.get(icon.src)
    expect(reply.status()).toBe(200)
    expect(reply.headers()['content-type']).toMatch(/image\/png/)
  }
  await page.goto('/desk')
  await expect(page.locator('link[rel="manifest"]')).toHaveAttribute('crossorigin', 'use-credentials')
})

test('a worker whose script is lost is an error of the page that names the file and the reason', async ({ page }) => {
  const errors = trackErrors(page)
  await page.context().route('**/sw.js', (route) => route.abort('connectionreset'))
  await page.goto('/desk')
  await expect.poll(errors).toEqual(['An unknown error occurred when fetching the script. /sw.js did not arrive: net::ERR_CONNECTION_RESET'])
})

test('registers the worker, which takes control and keeps built files only', async ({ page }) => {
  await page.goto('/settings?item=node')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await page.reload()
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
  await page.getByRole('link', { name: 'Organization' }).first().waitFor()
  const kept = await page.evaluate(async () => {
    const urls: string[] = []
    for (const name of await caches.keys()) for (const request of await (await caches.open(name)).keys()) urls.push(new URL(request.url).pathname)
    return urls
  })
  expect(kept.some((path) => path.startsWith('/assets/'))).toBe(true)
  // The page and the API are never kept: the pages carry the write token, and the API holds the org's data.
  expect(kept.filter((path) => !path.startsWith('/assets/') && !path.startsWith('/icons/') && path !== '/offline.html' && path !== '/offline.css')).toEqual([])
})

test('does not keep the page the node answers for a built file it does not have', async ({ page }) => {
  await page.goto('/settings?item=node')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await page.reload()
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
  // The node answers any path it does not know with the page: asking for a built file that is gone gets a 200 page.
  const answer = await page.evaluate(async () => {
    const first = await fetch('/assets/gone-OLDHASH.js')
    await fetch('/icons/gone.png')
    return { type: first.headers.get('content-type') }
  })
  expect(answer.type).toMatch(/html/)
  const kept = await page.evaluate(async () => {
    const urls: string[] = []
    for (const name of await caches.keys()) for (const request of await (await caches.open(name)).keys()) urls.push(new URL(request.url).pathname)
    return urls
  })
  expect(kept.filter((path) => path.includes('gone'))).toEqual([])
})

test('shows an offline page, and never a page it kept, when the node cannot be reached', async ({ page, context }) => {
  await page.goto('/settings?item=node')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await page.reload()
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
  await context.setOffline(true)
  await page.goto('/settings?item=node').catch(() => undefined)
  await expect(page.getByRole('heading', { name: 'The node cannot be reached' })).toBeVisible()
  await context.setOffline(false)
  await page.goto('/settings?item=node')
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
})

test('forgets the built files it kept when it is told the viewer signed out', async ({ page, request }) => {
  await page.goto('/settings?item=node')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await page.reload()
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
  expect(await page.evaluate(async () => (await caches.keys()).includes('agency-assets-1'))).toBe(true)
  // Files that no page asks for. One that a page asks for after the word is kept anew, so the store itself may be there again.
  const files = ['/assets/kept-before.js', '/assets/kept-before.css', '/icons/kept-before.png']
  const keptFiles = () => page.evaluate(async (paths) => (await Promise.all(paths.map((path) => caches.match(path)))).filter((kept) => kept !== undefined).length, files)
  await page.evaluate(async (paths) => {
    const store = await caches.open('agency-assets-1')
    for (const path of paths) await store.put(path, new Response('kept'))
  }, files)
  expect(await keptFiles()).toBe(files.length)
  // Told that the viewer signed out, the worker deletes them.
  await page.evaluate(() => navigator.serviceWorker.controller?.postMessage({ type: 'signed-out' }))
  await expect.poll(keptFiles).toBe(0)
  expect(request).toBeDefined()
})
