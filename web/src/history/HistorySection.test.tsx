import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { HISTORY_MOST_PAGES, HISTORY_PAGE } from '../api/lazyQueries/history'
import { phoneWidth } from '../test/phoneWidth'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** The page's row under the organization in the main menu. */
const historyRow = () => screen.queryByRole('link', { name: 'History' })
/** The chart is there for everyone, and is what opens for who does not have the page. */
const otherRow = () => waitFor(() => expect(screen.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page'))
const versionsShown = () => screen.queryAllByText(/^Version \d+$/).map((one) => one.textContent)
const refused = (status: number) => (): Promise<Response> => Promise.resolve(new Response(JSON.stringify({ error: 'no' }), { status, headers: { 'content-type': 'application/json' } }))
const isHistory = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname.endsWith('/history')
/** A read of the screen's pages, not the page's one-entry test of whether the viewer is the owner. */
const isPageRead = (request: Request): boolean => isHistory(request) && new URL(request.url, 'http://mock.local').searchParams.get('limit') === String(HISTORY_PAGE)

describe('the owner’s history, on a page of the organization', () => {
  it('draws what the node says of each version, newest first: the sample’s kept version, the gap, and the version compared across it', async () => {
    renderApp({ path: '/org?page=history', node: createTestNode({ history: 3 }), enrolled: true })
    expect(await screen.findByRole('link', { name: 'History' })).toBeInTheDocument()
    await screen.findByText('Version 3')
    expect(versionsShown()).toEqual(['Version 3', 'Version 2', 'Version 1'])
    expect(screen.getByText('create the org Acme')).toBeInTheDocument()
    // Versions 1 and 3 say when they were signed; version 2, which the node does not keep, says nothing of it.
    expect(screen.getAllByText(/^signed /)).toHaveLength(2)
    expect(screen.getByText('by root key 3f9c-a1b2-77d0-e4c5')).toBeInTheDocument()
    // The node does not keep version 2: it is in its place, said so.
    expect(screen.getByText('This node does not keep this version.')).toBeInTheDocument()
    // Version 3 is counted from version 1, and its signature was not checked.
    expect(screen.getByText('Its changes are counted from version 1, since the versions between are not kept here.')).toBeInTheDocument()
    expect(screen.getByText(/^The signature was not checked/)).toBeInTheDocument()
    expect(screen.getByText('add member bob (Bob)')).toBeInTheDocument()
  })

  it('says a valid signature, an invalid one, and a fork, each as the node says it, and gives no verdict of its own', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient(async (request) => {
      if (!isHistory(request)) return node.handle(request)
      return new Response(
        JSON.stringify({
          entries: [
            { version: 1, at: '2026-11-24T12:00:00Z', signature: 'valid', signedBy: 'root key a', follows: true, changes: ['create the org Acme'], isKept: true },
            { version: 2, at: '2026-11-25T12:00:00Z', signature: 'invalid', follows: false, changes: ['remove member bob'], isKept: true },
          ],
        }),
        { headers: { 'content-type': 'application/json' } },
      )
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await screen.findByText('Version 2')
    expect(screen.getByText('The signature is valid')).toBeInTheDocument()
    expect(screen.getByText(/^The signature is not valid/)).toBeInTheDocument()
    expect(screen.getByText('It does not follow the version before it: the history forks here.')).toBeInTheDocument()
  })

  it('never draws a version an agent’s or a unit’s key signed like one the root signed: the node’s naming line for the signer, and the kind it is', async () => {
    const node = createTestNode({ history: 3 })
    const agentBy = 'agent scout, with key 3f9c-a1b2 of unit dev, marked by the root’s node, asked as "staffing"'
    const unitBy = 'alice, with key 77d0-e4c5 of unit dev, marked by the root’s node'
    const client = createApiClient(async (request) => {
      if (!isHistory(request)) return node.handle(request)
      const kept = { at: '2026-11-24T12:00:00Z', signature: 'valid', follows: true, changes: ['add worker w1'], isKept: true }
      return Response.json({
        entries: [
          { version: 1, ...kept, signedBy: 'root key 3f9c-a1b2-77d0-e4c5' },
          { version: 2, ...kept, signedBy: agentBy, unit: 'dev', agent: 'scout', note: 'staffing' },
          { version: 3, ...kept, signedBy: unitBy, unit: 'dev' },
          { version: 4, ...kept, signedBy: 'recovery key 9a9a-1111' },
        ],
      })
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await screen.findByText('Version 4')
    const signers = [...document.querySelectorAll('[data-signer]')]
    expect(signers.map((one) => [one.getAttribute('data-signer'), one.textContent?.trim()])).toEqual([
      ['root', 'by recovery key 9a9a-1111'],
      ['unit', `by ${unitBy}`],
      ['agent', `by ${agentBy}`],
      ['root', 'by root key 3f9c-a1b2-77d0-e4c5'],
    ])
  })

  it('reads a long history page after page, each after the last version read, before drawing it, and draws it newest first', async () => {
    const node = createTestNode({ history: HISTORY_PAGE + 30 })
    const asked: string[] = []
    const client = createApiClient((request) => {
      if (isPageRead(request)) asked.push(new URL(request.url, 'http://mock.local').search)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await screen.findByText(`Version ${HISTORY_PAGE + 30}`)
    expect(versionsShown()).toEqual(Array.from({ length: HISTORY_PAGE + 30 }, (_none, index) => `Version ${HISTORY_PAGE + 30 - index}`))
    expect(asked).toEqual([`?limit=${HISTORY_PAGE}`, `?after=${HISTORY_PAGE}&limit=${HISTORY_PAGE}`])
  })

  it('says the list could not be read, in place, when a later page fails, and draws no part of it as if it were the whole', async () => {
    const node = createTestNode({ history: HISTORY_PAGE + 5 })
    const client = createApiClient((request) => (isHistory(request) && new URL(request.url, 'http://mock.local').searchParams.has('after') ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    expect(versionsShown()).toHaveLength(0)
  })

  it('stops after the most pages, so that a node that keeps saying more is not read for ever', async () => {
    const node = createTestNode({ history: 3 })
    const pageAsked = (after: number) => ({ entries: [{ version: after + 1, changes: [], isKept: true }], more: true })
    let asked = 0
    const client = createApiClient(async (request) => {
      if (!isHistory(request)) return node.handle(request)
      if (isPageRead(request)) asked += 1
      return Response.json(pageAsked(Number(new URL(request.url, 'http://mock.local').searchParams.get('after') ?? 0)))
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await screen.findByText(`Version ${HISTORY_MOST_PAGES}`)
    expect(asked).toBe(HISTORY_MOST_PAGES)
    expect(versionsShown()[0]).toBe(`Version ${HISTORY_MOST_PAGES}`)

  })

  it('stops at a page that brings no version after the last one read, and draws each version once', async () => {
    const node = createTestNode({ history: 3 })
    let asked = 0
    const client = createApiClient(async (request) => {
      if (!isHistory(request)) return node.handle(request)
      if (isPageRead(request)) asked += 1
      return Response.json({ entries: [{ version: 1, changes: [], isKept: true }], more: true })
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await screen.findByText('Version 1')
    expect(asked).toBe(2)
    expect(versionsShown()).toEqual(['Version 1'])
  })

  it('says the list could not be read, in place, when the owner’s test passed and the first page did not', async () => {
    const node = createTestNode({ history: 3 })
    const isFirstPage = (request: Request): boolean => isHistory(request) && new URL(request.url, 'http://mock.local').searchParams.get('limit') === String(HISTORY_PAGE)
    const client = createApiClient((request) => (isFirstPage(request) ? refused(403)() : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(versionsShown()).toHaveLength(0)
    expect(historyRow()).toBeInTheDocument()
  })

  it('draws a bar, and no alert, while the first page is read', async () => {
    const node = createTestNode({ history: 3 })
    const isFirstPage = (request: Request): boolean => isHistory(request) && new URL(request.url, 'http://mock.local').searchParams.get('limit') === String(HISTORY_PAGE)
    let asked = 0
    const client = createApiClient((request) => {
      if (!isFirstPage(request)) return node.handle(request)
      asked += 1
      return new Promise<Response>(() => undefined)
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    // The suite's waitFor: vi.waitFor gives up after a second of its own, less than drawing the app and loading the row's code can take on a busy machine.
    await waitFor(() => expect(asked).toBeGreaterThan(0))
    expect(document.querySelector('.skeleton, [aria-busy="true"]')).not.toBeNull()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(versionsShown()).toHaveLength(0)
  })

  it('is a page under the organization in the menu for the owner, and the one that is open', async () => {
    renderApp({ path: '/org?page=history', node: createTestNode({ history: 3 }), enrolled: true })
    await screen.findByText('Version 3')
    expect(historyRow()).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('heading', { level: 2, name: 'History' })).toBeInTheDocument()
  })

  it('does not ask a node that does not list the capability, says it does not report the history, and has no row in the menu', async () => {
    const node = createTestNode()
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await otherRow()
    expect(asked.some((path) => path.endsWith('/history'))).toBe(false)
    expect(historyRow()).not.toBeInTheDocument()
  })

  it('shows nothing, says nothing and has no row in the menu for anyone the node answers 403 (not the owner)', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient((request) => (isHistory(request) ? refused(403)() : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    await otherRow()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(historyRow()).not.toBeInTheDocument()
  })

  it('is not taken from the owner by a failure: the row stays and says so in place', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient((request) => (isHistory(request) ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(historyRow()).toBeInTheDocument()
  })

  it('says a failure to read what the node says of itself in place, and does not call it a node without a history', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname === '/api/about' ? refused(500)() : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('This node does not report the history yet.')).not.toBeInTheDocument()
  })

  it('says a history with no version so, never a count made up', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient(async (request) => (isHistory(request) ? new Response(JSON.stringify({ entries: [] }), { headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByText('The node keeps no version of this org.')).toBeInTheDocument()
  })

  it('draws a change without a character that reorders the line', async () => {
    const node = createTestNode({ history: 3 })
    const client = createApiClient(async (request) => (isHistory(request) ? new Response(JSON.stringify({ entries: [{ version: 1, changes: [`add member bo${String.fromCodePoint(0x202e)}b`], isKept: true }] }), { headers: { 'content-type': 'application/json' } }) : node.handle(request)))
    const { container } = renderApp({ path: '/org?page=history', node, client, enrolled: true })
    expect(await screen.findByText('add member bo?b')).toBeInTheDocument()
    expect(container.textContent).not.toContain(String.fromCodePoint(0x202e))
  })

  it('asks the node nothing of what it says of itself or of the history for a hosted member, who has no such row', async () => {
    const node = createTestNode({ history: 3, guest: { member: 'dave', label: 'Dave' } })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    // A phone's width, where the list is the whole screen: beside the list the devices would be open, which ask what
    // the node says of itself to rename a device, as a guest may (docs/protocol.md).
    const restore = phoneWidth()
    try {
      renderApp({ path: '/settings', node, client, enrolled: true })
      await screen.findByRole('button', { name: /^Browsers and apps/ })
      expect(historyRow()).not.toBeInTheDocument()
      expect(asked.some((path) => path.endsWith('/history'))).toBe(false)
      expect(asked).not.toContain('/api/about')
    } finally {
      restore()
    }
  })

  it('reads no history for a hosted member, even once the node has said what it takes', async () => {
    const node = createTestNode({ history: 3, deviceRename: true, guest: { member: 'dave', label: 'Dave' } })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org?page=history', node, client, enrolled: true })
    // The address leads a hosted member to their decisions; the devices they open next read what the node says of itself, to rename one: that answer is then in the cache the rows' access reads.
    await userEvent.click(await screen.findByRole('link', { name: 'Settings' }))
    await userEvent.click(await screen.findByRole('link', { name: 'Browsers and apps that sign' }))
    expect((await screen.findAllByRole('button', { name: /^Rename / })).length).toBeGreaterThan(0)
    expect(historyRow()).not.toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/history'))).toBe(false)
  })

  it('says it in Japanese', async () => {
    renderApp({ path: '/org?page=history', node: createTestNode({ history: 3 }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('link', { name: '組織の変更履歴' })).toBeInTheDocument()
    expect(await screen.findByText('版 3')).toBeInTheDocument()
    expect(screen.getByText(/新しい順に見ます/)).toBeInTheDocument()
    expect(screen.getByText('このノードは、この版を保管していません。')).toBeInTheDocument()
    expect(within(document.body).getByText(/^署名は確かめていません/)).toBeInTheDocument()
  })
})
