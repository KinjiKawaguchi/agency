import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { act, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { TEAM_KEY } from '../api/queries'
import { currentQueryClient, refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => warmInbox())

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
    renderApp({ siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(strip()).toHaveTextContent(/^A copy from /))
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
    renderApp({ client, node })
    await waitFor(() => expect(strip()).toHaveTextContent('Not read yet'))
    expect(strip().querySelector('use')).toHaveAttribute('href', '#i-clock')
  })

  it('says it in Japanese', async () => {
    renderApp({ locale: 'ja', siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(strip()).toHaveTextContent(/に読んだ写し$/))
  })

  it('keeps its element and class whether it says something or not', async () => {
    renderApp({ siteError: 'The team’s node did not answer.' })
    await waitFor(() => expect(document.querySelector('.node-notice')).not.toBeNull())
    const before = strip()
    const classBefore = before.className
    await waitFor(() => expect(strip()).toHaveTextContent(/^A copy from /))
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
    renderApp({ client })
    await waitFor(() => expect(strip()).toHaveTextContent('The node cannot be reached'))
    expect(strip().querySelector('use')).toHaveAttribute('href', '#i-plug')
    await refreshQueries()
    expect(strip()).toHaveTextContent('The node cannot be reached')
    state.isDown = false
    await refreshQueries()
    await waitFor(() => expect(strip()).not.toHaveTextContent('The node cannot be reached'))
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
    renderApp({ client })
    await waitFor(() => expect(strip()).toHaveTextContent('The node cannot be reached'))
    isHeld = true
    void currentQueryClient().refetchQueries({ type: 'active' })
    await waitFor(() => expect(held.length).toBeGreaterThan(0))
    expect(strip()).toHaveTextContent('The node cannot be reached')
    await act(async () => {
      isHeld = false
      held.forEach((release) => release())
    })
    await waitFor(() => expect(strip()).toHaveTextContent('The node cannot be reached'))
  })

  it('says nothing about an expired sign-in, which has its own banner', async () => {
    const node = createTestNode()
    const client = createApiClient(
      (request) => (request.redirect === 'manual' ? Promise.resolve(new Response(null, { status: 302, headers: { location: 'https://login.example.test/' } })) : Promise.reject(new TypeError('Failed to fetch'))),
      { hostname: () => 'agency.example.test', isOnline: () => true },
      { confirmAfterMs: 0 },
    )
    renderApp({ client, node })
    await screen.findByRole('button', { name: 'Reload' })
    expect(strip()).toBeEmptyDOMElement()
  })
})

describe('where the strip is, and how tall', () => {
  it('is the first thing in the pane, above the menu of the page, and not in the rail or the bar of the entries', () => {
    expect(source('app/router.tsx')).toMatch(/<div className="shell-body">\s*<NodeNoticeLine \/>\s*<ShellTop \/>/)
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
