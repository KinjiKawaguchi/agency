import { expect, test } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http'
import { join } from 'node:path'

// The desktop app's sign-in page, the post its form makes and the node's 303, exactly as the node answers
// (`testdata/loopback-sign-in.json`, which a test of the node writes and keeps equal to what it serves).
type Answer = { status: number; headers: Record<string, string>; body: string }
const fixture = JSON.parse(readFileSync(join(import.meta.dirname, '..', '..', 'testdata', 'loopback-sign-in.json'), 'utf8')) as {
  page: Answer
  form: string
  redirect: Answer
}

const STATE = 'c3RhdGUtb2YtdGhlLWRlc2t0b3AtYXBwLTAxMjM0NTY'
const CHALLENGE = 'Y2hhbGxlbmdlLW9mLXRoZS1kZXNrdG9wLWFwcC0wMTI'
const CODE = 'Y29kZS1tYWRlLWJ5LXRoZS1ub2RlLTAxMjM0NTY3ODk'

function filled(text: string, port: number): string {
  return text.replaceAll('{state}', STATE).replaceAll('{challenge}', CHALLENGE).replaceAll('{code}', CODE).replaceAll('{port}', String(port))
}

async function listen(server: Server, host: string): Promise<number> {
  await new Promise<void>((resolve) => server.listen(0, host, resolve))
  const address = server.address()
  if (address === null || typeof address === 'string') throw new Error('no port')
  return address.port
}

function send(response: ServerResponse, answer: Answer, port: number, policy?: string) {
  const headers = Object.fromEntries(Object.entries(answer.headers).map(([name, value]) => [name, filled(value, port)]))
  if (policy !== undefined) headers['content-security-policy'] = policy
  response.writeHead(answer.status, headers)
  response.end(filled(answer.body, port))
}

type Posted = { body: string; origin?: string; site?: string; type?: string }

/** The desktop app's listener on a loopback port, and a node stand-in on `localhost`, another origin, that serves the page and answers its post as the node does. */
async function start(policy?: string) {
  const callbacks: string[] = []
  const referrers: (string | undefined)[] = []
  const listener = createServer((request, response) => {
    // A browser may also ask the page it lands on for an icon; only the callback is the desktop app's.
    if (request.url?.startsWith('/callback') === true) {
      callbacks.push(request.url)
      referrers.push(request.headers.referer)
    }
    response.end('Return to the Agency desktop app.')
  })
  const port = await listen(listener, '127.0.0.1')
  const posts: Posted[] = []
  const node = createServer((request: IncomingMessage, response: ServerResponse) => {
    if (request.method === 'GET') return send(response, fixture.page, port, policy)
    let body = ''
    request.on('data', (chunk: Buffer) => (body += chunk.toString()))
    request.on('end', () => {
      posts.push({ body, origin: request.headers.origin, site: request.headers['sec-fetch-site'] as string | undefined, type: request.headers['content-type'] })
      send(response, fixture.redirect, port)
    })
  })
  // Both loopback families, since a browser may take `localhost` as either.
  const nodePort = await listen(node, '::')
  const close = () => {
    for (const server of [listener, node]) {
      server.closeAllConnections()
      server.close()
    }
  }
  return { port, nodePort, callbacks, referrers, posts, close }
}

const pagePath = (port: number) => `/app/handoff?state=${STATE}&challenge=${CHALLENGE}&via=loopback&port=${port}`

test('the confirmed sign-in reaches the desktop app on its loopback port, with the code in the query', async ({ page, browserName }) => {
  const run = await start()
  try {
    await page.goto(`http://localhost:${run.nodePort}${pagePath(run.port)}`)
    await expect(page.getByText(`port ${run.port}`)).toBeVisible()
    await page.getByRole('button', { name: 'Sign in the desktop app' }).click()
    await expect.poll(() => run.callbacks).toEqual([`/callback?code=${CODE}&state=${STATE}`])
    expect(page.url()).toBe(`http://127.0.0.1:${run.port}/callback?code=${CODE}&state=${STATE}`)
    expect(run.referrers, 'nothing of the page reaches the listener').toEqual([undefined])

    // The form posts what the node reads, in its order, as the node's guard requires it.
    expect(run.posts).toHaveLength(1)
    const posted = run.posts[0]
    if (posted === undefined) throw new Error('no post')
    expect(posted.body).toBe(filled(fixture.form, run.port))
    expect(posted.type).toBe('application/x-www-form-urlencoded')
    // The node takes the post only with its own origin; the page's referrer policy keeps it from being `null`.
    expect(posted.origin).toBe(`http://localhost:${run.nodePort}`)
    // Fetch metadata goes only to a trustworthy origin. Chromium counts `http://localhost` as one; this test does not
    // rely on WebKit doing so (the node itself is reached over https), so for WebKit it checks only a value it sends.
    if (browserName === 'chromium' || posted.site !== undefined) expect(posted.site).toBe('same-origin')
  } finally {
    run.close()
  }
})

// Chromium applies form-action to the redirect that follows a post, so without the loopback source it stops there: that
// is why the page names it. Firefox follows the redirect whatever form-action says (seen with the Firefox Playwright
// ships), and WebKit's behavior is not asserted; neither is a reason to drop the source.
test("without the loopback source in form-action, Chromium does not follow the node's redirect", async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'form-action on the redirect after a post is asserted for Chromium only')
  const selfOnly = (fixture.page.headers['content-security-policy'] ?? '').replace(' http://127.0.0.1:*', '')
  expect(selfOnly).toContain("form-action 'self'")
  expect(selfOnly).not.toContain('127.0.0.1')
  const run = await start(selfOnly)
  try {
    await page.goto(`http://localhost:${run.nodePort}${pagePath(run.port)}`)
    await page.getByRole('button', { name: 'Sign in the desktop app' }).click()
    await expect.poll(() => run.posts.length).toBe(1)
    await page.waitForTimeout(1000)
    expect(run.callbacks).toEqual([])
    expect(page.url()).not.toContain('127.0.0.1')
  } finally {
    run.close()
  }
})
