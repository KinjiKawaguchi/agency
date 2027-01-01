import { act, render, screen, waitFor } from '@testing-library/react'
import { createMemoryHistory } from '@tanstack/react-router'
import { createApiClient } from '@/api/client'
import { aboutQuery, DECISIONS_KEY, decisionsQuery, meQuery, teamQuery } from '@/api/queries'
import { createQueryClient } from '@/api/queryClient'
import { pile } from '@/test/pile'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { warmInbox, warmSettings } from '@/test/warmPages'
import { App } from './App'
import { FIRST_DRAWING_WAITS_MS, isClaimPath, readAhead, readOrLate, startOfApp } from './readAhead'

// The settings are the page that a test opens after the inbox.
beforeAll(async () => {
  await Promise.all([warmInbox(), warmSettings()])
})
afterEach(() => vi.unstubAllGlobals())

const APP = '/api/orgs/acme/teams/app/view'
const SITE = '/api/orgs/acme/teams/site/view'
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname

/** A node, the paths asked of it, and a client of it. `answer` stands in for the node where it gives something. */
function nodeWith(answer: (path: string) => Promise<Response> | undefined = () => undefined) {
  const node = createTestNode()
  const asked: string[] = []
  const send = (request: Request): Promise<Response> => {
    asked.push(pathOf(request))
    return answer(pathOf(request)) ?? node.handle(request)
  }
  return { asked, send, client: createApiClient(send), count: (path: string) => asked.filter((one) => one === path).length }
}

const draw = (client: ReturnType<typeof createApiClient>, queryClient: ReturnType<typeof createQueryClient>, path = '/desk') => {
  const history = createMemoryHistory({ initialEntries: [path] })
  return { history, ...render(<App client={client} queryClient={queryClient} history={history} keyStore={testKeyStore()} locale="en" />) }
}

/** The requests of the inbox, once they are there. */
const requests = (): Promise<HTMLElement[]> => screen.findAllByRole('option')

const never = (): Promise<Response> => new Promise(() => undefined)

/** An answer that comes when the test says so. */
function held(answer: () => Response) {
  let open: (() => void) | undefined
  const opened = new Promise<void>((resolve) => (open = resolve))
  return { reply: () => opened.then(answer), release: () => open?.() }
}

describe('what is asked before the app is drawn', () => {
  it('is the viewer and what the node can do, until the node has said who that is', async () => {
    const { asked, client } = nodeWith((path) => (path === '/api/me' ? never() : undefined))
    void readAhead(client, createQueryClient([]))
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(asked).toEqual(['/api/me', '/api/about'])
  })

  it('reads the decision log and asks each team for its groups by the one answer of what the node can do', async () => {
    const { asked, client } = nodeWith()
    await readAhead(client, createQueryClient([]))
    await waitFor(() => expect(asked).toHaveLength(5))
    expect(asked).toEqual(['/api/me', '/api/about', '/api/decisions', APP, SITE])
  })

  it('ends when the teams and the log have been read, so that a page drawn then has them', async () => {
    const node = createTestNode()
    const late = held(() => new Response())
    const { client } = nodeWith((path) => (path === SITE ? late.reply().then(() => node.handle(new Request(`http://mock.local${SITE}?holds=apart&talk=apart`))) : undefined))
    const queries = createQueryClient([])
    let hasEnded = false
    const read = readAhead(client, queries).then(() => (hasEnded = true))
    await waitFor(() => expect(queries.getQueryData(teamQuery(client, 'acme', 'app').queryKey)).toBeDefined())
    expect(hasEnded).toBe(false)
    late.release()
    await read
    for (const key of [teamQuery(client, 'acme', 'site').queryKey, decisionsQuery(client).queryKey, aboutQuery(client).queryKey]) expect(queries.getQueryData(key)).toBeDefined()
  })

  it('asks the node once more what it can do when the early answer failed, and reads the teams by that', async () => {
    let failures = 1
    const { client, count } = nodeWith((path) => (path === '/api/about' && failures-- > 0 ? Promise.resolve(new Response('{}', { status: 503 })) : undefined))
    const queries = createQueryClient([])
    await readAhead(client, queries)
    await waitFor(() => expect(queries.getQueryData(teamQuery(client, 'acme', 'site').queryKey)).toBeDefined())
    expect(count('/api/about')).toBe(2)
    expect(queries.getQueryData(aboutQuery(client).queryKey)).toBeDefined()
  })

  it('asks the node anew when what it can do is read again, and does not give the early answer twice', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    await waitFor(() => expect(queries.getQueryData(aboutQuery(client).queryKey)).toBeDefined())
    expect(count('/api/about')).toBe(1)
    await queries.refetchQueries({ queryKey: aboutQuery(client).queryKey })
    expect(count('/api/about')).toBe(2)
  })

  it('keeps nothing of what the node can do for a member the node hosts', async () => {
    const node = createTestNode()
    const owner = (await (await node.handle(new Request('http://mock.local/api/me'))).json()) as Record<string, unknown>
    const { client, count } = nodeWith((path) => (path === '/api/me' ? Promise.resolve(Response.json({ ...owner, guest: { org: 'acme', member: 'guest' } })) : undefined))
    const queries = createQueryClient([])
    await readAhead(client, queries)
    await waitFor(() => expect(queries.getQueryData(teamQuery(client, 'acme', 'site').queryKey)).toBeDefined())
    expect(count('/api/about')).toBe(1)
    expect(queries.getQueryState(aboutQuery(client).queryKey)).toBeUndefined()
  })

  it('is nothing more when the viewer could not be read, and no failure is left without a hearer', async () => {
    const { asked, client } = nodeWith((path) => (path === '/api/me' ? Promise.resolve(new Response('{}', { status: 403 })) : undefined))
    await expect(readAhead(client, createQueryClient([]))).resolves.toBeUndefined()
    expect(asked).toEqual(['/api/me', '/api/about'])
  })

  it.each([
    ['/claim', true],
    ['/claim/continue', true],
    ['/claims', false],
    ['/desk', false],
    ['/', false],
  ])('is nothing on the claim page: %s', async (path, isClaim) => {
    const { asked, send } = nodeWith()
    vi.stubGlobal('fetch', send)
    const start = startOfApp(path)
    await new Promise((resolve) => setTimeout(resolve, 50))
    expect(isClaimPath(path)).toBe(isClaim)
    expect(asked.includes('/api/me')).toBe(!isClaim)
    expect(start.queryClient.getQueryData(meQuery(start.client).queryKey) === undefined).toBe(isClaim)
    await expect(start.read).resolves.toBeUndefined()
  })
})

describe('the first drawing', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  /** Whether the drawing has begun, for a read that ends when the test says so. */
  function waiting() {
    let end: (() => void) | undefined
    const state = { hasBegun: false, end: () => end?.() }
    void readOrLate(new Promise<void>((resolve) => (end = resolve))).then(() => (state.hasBegun = true))
    return state
  }

  it('begins as soon as what is read ahead is there', async () => {
    const drawing = waiting()
    await vi.advanceTimersByTimeAsync(FIRST_DRAWING_WAITS_MS - 1)
    expect(drawing.hasBegun).toBe(false)
    drawing.end()
    await vi.advanceTimersByTimeAsync(0)
    expect(drawing.hasBegun).toBe(true)
  })

  it('waits a tenth of a second at the most for a node that is far or does not answer', async () => {
    const drawing = waiting()
    await vi.advanceTimersByTimeAsync(100)
    expect(drawing.hasBegun).toBe(true)
  })
})

describe('the app drawn after it', () => {
  it('shows the requests with one read of the viewer, one of the decision log, and one of each team', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    await waitFor(() => expect(queries.getQueryData(teamQuery(client, 'acme', 'site').queryKey)).toBeDefined())
    draw(client, queries)
    expect((await requests()).length).toBeGreaterThan(0)
    expect([count('/api/me'), count('/api/decisions'), count(APP), count(SITE)]).toEqual([1, 1, 1, 1])
  })

  it('joins the read of the viewer that is still on its way, and reads the log once after it', async () => {
    const node = createTestNode()
    const me = await node.handle(new Request('http://mock.local/api/me')).then((answer) => answer.text())
    const late = held(() => new Response(me, { headers: { 'content-type': 'application/json' } }))
    const { client, count } = nodeWith((path) => (path === '/api/me' ? late.reply() : undefined))
    const queries = createQueryClient([])
    void readAhead(client, queries)
    draw(client, queries)
    await screen.findByRole('navigation', { name: 'Main menu' })
    // Long enough for a screen that would not wait for the viewer to read the log.
    await act(() => new Promise((resolve) => setTimeout(resolve, 200)))
    expect(count('/api/decisions')).toBe(0)
    await act(async () => late.release())
    expect((await requests()).length).toBeGreaterThan(0)
    await act(() => new Promise((resolve) => setTimeout(resolve, 200)))
    expect([count('/api/me'), count('/api/decisions')]).toEqual([1, 1])
  })

  it('reads the viewer anew for a page that is opened after a later answer, as a held change may stand in it', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    const { history } = draw(client, queries)
    await requests()
    await act(() => queries.refetchQueries({ queryKey: ['me'] }))
    const before = count('/api/me')
    await act(async () => history.push('/settings'))
    await waitFor(() => expect(count('/api/me')).toBeGreaterThan(before))
  })

  it('reads the viewer at once when a write asks for it, however new the first answer is', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    draw(client, queries)
    await requests()
    expect(count('/api/me')).toBe(1)
    await act(() => queries.invalidateQueries({ queryKey: ['me'] }))
    // More than once is right too: a part of the page that is drawn after this answer reads anew.
    expect(count('/api/me')).toBeGreaterThan(1)
  })

  it('reads the log anew where its only answer is older than the load of a page', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await queries.fetchQuery(meQuery(client))
    queries.setQueryData(decisionsQuery(client).queryKey, { entries: [] }, { updatedAt: Date.now() - 6_000 })
    draw(client, queries)
    await requests()
    await waitFor(() => expect(count('/api/decisions')).toBeGreaterThan(0))
  })

  it('reads the log anew for a page that is opened after a later answer', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    const { history } = draw(client, queries, '/settings')
    await screen.findByRole('heading', { level: 1 })
    await act(() => queries.refetchQueries({ queryKey: DECISIONS_KEY }))
    const before = count('/api/decisions')
    await act(async () => history.push('/desk'))
    await waitFor(() => expect(count('/api/decisions')).toBeGreaterThan(before))
  })

  it('reads the log at once when a decision asks for it, however new the first answer is', async () => {
    const { client, count } = nodeWith()
    const queries = createQueryClient([])
    await readAhead(client, queries)
    draw(client, queries)
    await requests()
    expect(count('/api/decisions')).toBe(1)
    await act(() => queries.invalidateQueries({ queryKey: DECISIONS_KEY }))
    // More than once is right too: a part of the page that is drawn after this answer reads anew.
    expect(count('/api/decisions')).toBeGreaterThan(1)
  })

  it('asks again for a viewer that could not be read, and says so in the words it would have without the early read', async () => {
    const refused = (path: string): Promise<Response> | undefined => (path === '/api/me' ? Promise.resolve(Response.json({ error: 'the node said no' }, { status: 403 })) : undefined)
    const said = async (isAhead: boolean): Promise<{ words: string | null; reads: number }> => {
      const { client, count } = nodeWith(refused)
      const queries = createQueryClient([])
      if (isAhead) await readAhead(client, queries)
      const early = count('/api/me')
      const { unmount } = draw(client, queries)
      const words = await waitFor(() => {
        const failed = document.querySelector('.inbox > [role="alert"]')
        if (failed === null) throw new Error('The inbox has not said that it failed.')
        return failed.textContent
      })
      unmount()
      return { words, reads: count('/api/me') - early }
    }
    const without = await said(false)
    const ahead = await said(true)
    expect(ahead.words).toBe(without.words)
    expect(without.words).toContain('The node did not give the answer.')
    expect(ahead.reads).toBeGreaterThan(0)
  })

  it('takes a request that the node holds as decided off the pile when the log comes, however late that is', async () => {
    const node = createTestNode()
    const view = (await (await node.handle(new Request(`http://mock.local${APP}`))).json()) as { view: { requests: { title: string; kind: string; answerWith: { kind: string; target: string }; options: { key: string }[] }[] } }
    const [decided, other] = view.view.requests.filter((request) => request.options.length > 0 || request.kind === 'question')
    if (decided === undefined || other === undefined) throw new Error('The sample has no two requests.')
    const choice = decided.options[0]?.key
    const entry = { id: 'e-0', org: 'acme', team: 'app', ...decided.answerWith, ...(choice === undefined ? {} : { choice }), text: 'go', decidedAt: '2026-11-24T12:00:00Z', state: { kind: 'queued', attempts: 1, nextAt: '2026-11-24T12:05:00Z' } }
    const log = held(() => Response.json({ entries: [entry] }))
    const { client } = nodeWith((path) => (path === '/api/decisions' ? log.reply() : undefined))
    const queries = createQueryClient([])
    void readAhead(client, queries)
    draw(client, queries)
    expect(await pile.findByText(other.title)).toBeInTheDocument()
    await act(async () => log.release())
    await waitFor(() => expect(pile.queryByText(decided.title)).not.toBeInTheDocument())
    expect(pile.queryByText(other.title)).toBeInTheDocument()
  })
})
