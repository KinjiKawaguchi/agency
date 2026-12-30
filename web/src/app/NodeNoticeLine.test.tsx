import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { act, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { TEAM_KEY } from '../api/queries'
import { currentQueryClient, refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

/** A page that says nothing of the teams by itself, so that the line at the top is what says it. */
const ELSEWHERE = '/devices'

const source = (file: string): string => readFileSync(join(process.cwd(), 'src', file), 'utf8')
const strip = (): HTMLElement => {
  const found = document.querySelector<HTMLElement>('.node-notice')
  if (found === null) throw new Error('the strip is not in the document')
  return found
}

/** A client whose calls fail as a network failure does while `state.isDown` is set. */
function clientOfNode() {
  const node = createTestNode()
  const state = { isDown: false }
  const client = createApiClient((request) => (state.isDown ? Promise.reject(new TypeError('Failed to fetch')) : node.handle(request)), { hostname: () => 'agency.example.test', isOnline: () => true }, { confirmAfterMs: 0 })
  return { client, node, state }
}

describe('the strip at the top of the pane', () => {
  it('is in the document as a status region while nothing has been read, and has nothing in it', async () => {
    renderApp({ client: createApiClient(() => new Promise<Response>(() => undefined)) })
    await waitFor(() => expect(document.querySelector('.node-notice')).not.toBeNull())
    expect(strip()).toHaveAttribute('role', 'status')
    expect(strip()).toBeEmptyDOMElement()
  })

  it('says nothing, and is empty, for a team shown as a replica whose refresh worked', async () => {
    renderApp()
    await waitFor(() => expect(currentQueryClient().getQueryData([...TEAM_KEY, 'acme', 'site'])).toMatchObject({ status: 'ready', team: { source: { kind: 'replica' } } }))
    await refreshQueries()
    expect(strip()).toBeEmptyDOMElement()
  })

  it('says a copy, with the time, when the refresh of a team shown as a replica failed', async () => {
    renderApp({ path: ELSEWHERE, siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(strip()).toHaveTextContent(/^As read at /))
    expect(strip().querySelector('svg')).toHaveAttribute('aria-hidden', 'true')
    expect(strip().querySelector('use')).toHaveAttribute('href', '#i-copy')
  })

  it('says a team shown as a replica has not been read yet, when it has no time of a read', async () => {
    const node = createTestNode()
    const client = createApiClient(
      async (request) => {
        const response = await node.handle(request)
        const body = (await response.clone().json().catch(() => undefined)) as { source?: { kind?: string } } | undefined
        if (body?.source?.kind !== 'replica') return response
        const { fetchedAt: _unread, ...source } = body.source as Record<string, unknown>
        return Response.json({ ...body, source }, { status: response.status })
      },
      { hostname: () => 'agency.example.test', isOnline: () => true },
      { confirmAfterMs: 0 },
    )
    renderApp({ path: ELSEWHERE, client, node })
    await waitFor(() => expect(strip()).toHaveTextContent('Not read yet'))
    expect(strip().querySelector('use')).toHaveAttribute('href', '#i-clock')
  })

  it('says it in Japanese', async () => {
    renderApp({ path: ELSEWHERE, locale: 'ja', siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(strip()).toHaveTextContent(/に読んだ内容$/))
  })

  it('keeps its element and class whether it says something or not', async () => {
    renderApp({ path: ELSEWHERE, siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(document.querySelector('.node-notice')).not.toBeNull())
    const before = strip()
    const classBefore = before.className
    await waitFor(() => expect(strip()).toHaveTextContent(/^As read at /))
    expect(strip()).toBe(before)
    expect(strip().className).toBe(classBefore)
  })

  it('says nothing, and is empty, when the node answers with a failure of its own', async () => {
    renderApp({ failWith: 503 })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now.')
    expect(strip()).toBeEmptyDOMElement()
  })

  it('says the node cannot be reached once the tries have failed, and keeps saying it until a read works', async () => {
    const { client, state } = clientOfNode()
    state.isDown = true
    renderApp({ path: ELSEWHERE, client })
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Cannot connect to the home node.'))
    expect(document.querySelector('main .load-failed-mark')).toBeVisible()
    expect(strip()).toBeEmptyDOMElement()
    await refreshQueries()
    expect(screen.getByRole('alert')).toHaveTextContent('Cannot connect to the home node.')
    state.isDown = false
    await refreshQueries()
    await waitFor(() => expect(screen.queryByText('Cannot connect to the home node.')).not.toBeInTheDocument())
  })

  it('does not take the line away while a read that has never worked is tried again', async () => {
    const page = { hostname: () => 'agency.example.test', isOnline: () => true }
    const held: Array<() => void> = []
    let isHeld = false
    const client = createApiClient(
      () => (isHeld ? new Promise<Response>((_, reject) => held.push(() => reject(new TypeError('Failed to fetch')))) : Promise.reject(new TypeError('Failed to fetch'))),
      page,
      { confirmAfterMs: 0 },
    )
    renderApp({ path: ELSEWHERE, client })
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Cannot connect to the home node.'))
    isHeld = true
    void currentQueryClient().refetchQueries({ type: 'active' })
    await waitFor(() => expect(held.length).toBeGreaterThan(0))
    expect(screen.getByRole('alert')).toHaveTextContent('Cannot connect to the home node.')
    await act(async () => {
      isHeld = false
      held.forEach((release) => release())
    })
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Cannot connect to the home node.'))
  })

  it('says nothing about an expired sign-in, which has its own banner', async () => {
    const node = createTestNode()
    const client = createApiClient(
      (request) => (request.redirect === 'manual' ? Promise.resolve(new Response(null, { status: 302, headers: { location: 'https://login.example.test/' } })) : Promise.reject(new TypeError('Failed to fetch'))),
      { hostname: () => 'agency.example.test', isOnline: () => true },
      { confirmAfterMs: 0 },
    )
    renderApp({ client, node })
    await screen.findByRole('button', { name: 'Sign in' })
    expect(strip()).toBeEmptyDOMElement()
  })
})

describe('the strip on a page that says the same by itself', () => {
  it('is quiet about a copy while the list’s own line says which teams could not be read', async () => {
    renderApp({ siteError: 'The team’s node did not answer.' })
    expect(await screen.findByText(/^The requests of .+ could not be read$/)).toBeInTheDocument()
    await waitFor(() => expect(strip()).toBeEmptyDOMElement())
  })

  it('is quiet while the list says, with its button, that the node cannot be reached, so that it is said once', async () => {
    const { client, state } = clientOfNode()
    state.isDown = true
    renderApp({ client, retryDelays: [5, 5, 5, 5, 5] })
    expect(await screen.findByRole('alert')).toHaveTextContent('Cannot connect to the home node')
    await waitFor(() => expect(strip()).toBeEmptyDOMElement())
    expect(screen.getAllByText(/Cannot connect to the home node/)).toHaveLength(1)
  })

  it('says it once, in the list, when the node goes away after a first read and the requests stay', async () => {
    const { client, state } = clientOfNode()
    renderApp({ client, retryDelays: [5, 5, 5, 5, 5] })
    await waitFor(() => expect(currentQueryClient().getQueryData([...TEAM_KEY, 'acme', 'site'])).toMatchObject({ status: 'ready' }))
    const rows = (await screen.findAllByRole('option')).length
    state.isDown = true
    await refreshQueries()
    expect(await screen.findByRole('alert')).toHaveTextContent('The node cannot be reached')
    await waitFor(() => expect(strip()).toBeEmptyDOMElement())
    expect(screen.getAllByText(/The node cannot be reached/)).toHaveLength(1)
    expect(screen.getAllByRole('option')).toHaveLength(rows)
  })
})

describe('where the strip is, and how tall', () => {
  it('is the first thing in the pane, above the menu of the page, and not in the rail or the bar of the entries', () => {
    expect(source('app/router.tsx')).toMatch(/<div className="shell-body">\s*<NodeNoticeLine notice=\{notice\} \/>\s*<ShellTop \/>/)
  })

  it('takes one line of a fixed height when it has words, and no height and no padding when it is empty, with no border or background of its own', () => {
    const css = source('app/shell.css')
    const rules = [...css.matchAll(/(^|\n)([^\n{}]*\.node-notice[^\n{]*)\{([^}]*)\}/g)]
    const rule = (selector: string) => rules.find((one) => one[2]!.trim() === selector)
    const base = rule('.node-notice')
    expect(base, 'a rule for .node-notice').toBeDefined()
    expect(base![3]).toMatch(/\bheight:\s*24px;/)
    expect(base![3]).toMatch(/\bline-height:\s*24px;/)
    expect(base![3]).toMatch(/white-space:\s*nowrap;/)
    expect(base![3]).not.toMatch(/\b(border|background)\b/)
    expect(rules.filter((one) => one[2]!.trim() === '.node-notice' && /\bheight:/.test(one[3]!))).toHaveLength(1)
    const empty = rule('.node-notice:empty')
    expect(empty, 'a rule for .node-notice:empty').toBeDefined()
    expect(empty![3]).toMatch(/\bheight:\s*0;/)
    expect(empty![3]).toMatch(/\bpadding:\s*0;/)
    expect(empty![3]).not.toMatch(/display:\s*none/)
  })
})
