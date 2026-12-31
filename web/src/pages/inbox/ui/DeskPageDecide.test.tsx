import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { handled, openDecide, openFailedAnswer, openMenu } from '@/test/inboxMenus'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, decideAsTestDevice } from '@/test/testDevice'
import { pile } from '@/test/pile'
import { OUTBOX_STORAGE_KEY } from '@/outbox/storage'
import { priorityKey } from '@/outbox/entry'
import { warmInbox } from '@/test/warmPages'
import { filterTree } from './list/narrow/menus'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => Promise.all([warmInbox(), filterTree.load()]))

// What the page of the desk does with a decision: what it signs and keeps, when it sends, and where it goes next. DeskPage.test.tsx has the pile, the filters and the links.

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const CHANGE = { id: 'c1', org: 'acme', kind: 'addMember', member: 'carol', label: 'Carol', what: 'add member carol (Carol)', receivedAt: '2026-11-24T10:00:00Z' } as const

/** Uncaught errors of the page's own listeners (the keys), which the test does not see otherwise. */
const PROPOSAL_TARGET = 'r-20261124-113000-c3d4'
const QUESTION_TARGET = 'r-20261124-110000-a1b2'

/** A browser whose window is as wide as the queries asked for say. */
function stubMatchMedia(matching: readonly string[]): void {
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: matching.includes(query), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })
}

const PHONE = '(max-width: 719px)'

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
  window.localStorage.removeItem(OUTBOX_STORAGE_KEY)
})

function listenForErrors() {
  const errors: string[] = []
  const onError = (event: ErrorEvent) => {
    errors.push(event.message)
    event.preventDefault()
  }
  window.addEventListener('error', onError)
  return { errors, stop: () => window.removeEventListener('error', onError) }
}

describe('what the desk sends of a decision', () => {
  it('treats a stored option that is no longer offered as no choice', async () => {
    window.sessionStorage.setItem('agency.drafts', JSON.stringify([[`acme:app:${PROPOSAL_TARGET}`, { text: '', choice: 'former-option' }]]))
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    const box = await openDecide()
    expect(box.queryAllByRole('checkbox', { checked: true })).toHaveLength(0)
    expect(box.getByRole('button', { name: 'Decide' })).toBeDisabled()
    await userEvent.keyboard('{Meta>}{Enter}{/Meta}')
    expect(node.decisions()).toEqual([])
  })

  it('signs the option picked with its own label, not the first option’s', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Reject”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ choice: 'reject', choiceLabel: 'Reject' })
  })

  it('keeps the label of the option picked with a decision the node did not take', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const other = createApiClient((request) => node.handle(request))
    const client = createApiClient(async (request) => {
      if (request.method === 'POST' && request.url.endsWith('/envelopes')) {
        await decideAsTestDevice(other, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: PROPOSAL_TARGET }, title: PROPOSAL, text: 'x' })
      }
      return node.handle(request)
    })
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    await user.click(screen.getByRole('button', { name: /^Decide with/ }))
    const receipt = await screen.findByRole('alert')
    expect(within(receipt).getByText('Choice: “Reject”')).toBeInTheDocument()
    await refreshQueries(['team'])
    expect(await openFailedAnswer(PROPOSAL)).toHaveTextContent('Chose “Reject”.')
  })

  it('signs a decision once when the button is pressed twice before the first is signed', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    const decide = screen.getByRole('button', { name: 'Decide with “Approve”' })
    fireEvent.click(decide)
    fireEvent.click(decide)
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await new Promise((resolve) => setTimeout(resolve, 200))
    expect(node.decisions()).toHaveLength(1)
  })

  it('says a decision could not be signed, keeps what was picked, and signs it when it is pressed again', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let isDown = false
    const client = createApiClient(async (request) =>
      isDown && new URL(request.url, 'http://mock.local').pathname === '/api/devices' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : node.handle(request),
    )
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Reject/ }))
    // The list of devices the signature needs was read a moment ago; once it is older than the page keeps it, the signature reads it again.
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(Date.now() + 60_000)
    try {
      isDown = true
      await user.click(screen.getByRole('button', { name: 'Decide with “Reject”' }))
      expect(await screen.findByText(/Could not send/)).toBeInTheDocument()
      expect(node.decisions()).toEqual([])
      expect((await openDecide()).getByRole('checkbox', { name: /Reject/ })).toBeChecked()
      isDown = false
      await user.click(screen.getByRole('button', { name: 'Decide with “Reject”' }))
      await waitFor(() => expect(node.decisions()).toHaveLength(1))
    } finally {
      vi.useRealTimers()
    }
  })

  it('offers the first waiting request after replying to the last one', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await user.keyboard('j')
    expect(await screen.findByRole('heading', { level: 2, name: QUESTION })).toBeInTheDocument()
    const box = await openDecide(QUESTION)
    await user.type(box.getByRole('textbox', { name: /^Reply \(/ }), 'Postgres.')
    await user.click(box.getByRole('button', { name: 'Reply' }))
    expect(await screen.findByText('Replied')).toBeVisible()
    await user.click(screen.getByRole('button', { name: 'Next request' }))
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
  })

  it('opens the next request when the one sent was not the last', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await user.click(await screen.findByRole('button', { name: 'Next request' }))
    expect(await screen.findByRole('heading', { level: 2, name: PENDING })).toBeInTheDocument()
    expect(pile.queryByText(PROPOSAL)).toBeNull()
  })
})

describe('the keys of the desk', () => {
  it('pick no option that the request does not have, and say no error of it', async () => {
    const { errors, stop } = listenForErrors()
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN })
    await screen.findByRole('article')
    await user.keyboard('9')
    await new Promise((resolve) => setTimeout(resolve, 50))
    stop()
    expect(errors).toEqual([])
    expect(screen.getByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect(screen.queryByRole('alert')).toBeNull()
    expect((await openDecide()).queryAllByRole('checkbox', { checked: true })).toHaveLength(0)
  })

  it('do nothing while a recent decision is open in place of a request', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: '/desk?item=decided%3Ae-20261125-0910-0001' })
    await screen.findByRole('article', { name: 'Which hosting plan should the landing page use?' })
    await user.keyboard('1')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(node.decisions()).toEqual([])
    expect(JSON.parse(window.sessionStorage.getItem('agency.drafts') ?? '[]')).toEqual([])
  })
})

describe('the desk when only one request is left', () => {
  it('leaves the desk empty after it is sent, and does not open the request that was sent', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: PROPOSAL_TARGET }, title: PROPOSAL, text: 'x' })
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: QUESTION_TARGET }, title: QUESTION, text: 'x' })
    renderApp({ path: '/desk', node, enrolled: true })
    await user.click(await screen.findByRole('option', { name: (name) => name.includes(PENDING) }))
    const box = await openDecide(PENDING)
    await user.type(box.getByRole('textbox', { name: 'Your answer' }), 'Drop it.')
    await user.click(box.getByRole('button', { name: 'Decide' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(3))
    await waitFor(() => expect(pile.queryByText(PENDING)).toBeNull())
    expect(screen.queryByText(/This request is not in the inbox/)).toBeNull()
  })
})

describe('the confirmation before a decision is sent', () => {
  it('closes when it sends, also when the decision could not be signed, so that the failure is not hidden behind it', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    const client = createApiClient(async (request) =>
      new URL(request.url, 'http://mock.local').pathname === '/api/devices' ? new Response(JSON.stringify({ error: 'down' }), { status: 503, headers: { 'content-type': 'application/json' } }) : node.handle(request),
    )
    renderApp({ path: PROPOSAL_OPEN, node, client, enrolled: true, confirmBefore: true })
    await user.click((await openDecide()).getByRole('checkbox', { name: /Approve/ }))
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(Date.now() + 60_000)
    try {
      await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
      await user.click(await screen.findByRole('button', { name: 'Decide' }))
      expect(await screen.findByText(/Could not send/)).toBeInTheDocument()
      expect(screen.queryByRole('alertdialog')).toBeNull()
    } finally {
      vi.useRealTimers()
    }
  })
})

describe('the request that is open', () => {
  it('is the request, not a change to sign, when the viewer has one waiting', async () => {
    const node = createTestNode({ rootChanges: [CHANGE] })
    renderApp({ path: PROPOSAL_OPEN, node, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    expect(within(screen.getByRole('article')).queryByText('Needs a signature')).toBeNull()
  })

  it('is the change to sign when its key is the one named, and the keys decide nothing then', async () => {
    const user = userEvent.setup()
    const { errors, stop } = listenForErrors()
    const node = createTestNode({ rootChanges: [CHANGE] })
    renderApp({ path: '/desk?item=sign%3Ac1', node, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'Add Carol to the organization' })).toBeInTheDocument()
    await user.keyboard('1')
    await user.keyboard('{Meta>}{Enter}{/Meta}')
    await new Promise((resolve) => setTimeout(resolve, 100))
    stop()
    expect(errors).toEqual([])
    expect(node.decisions()).toEqual([])
    expect(screen.queryByText(/This request is not in the inbox/)).toBeNull()
  })

  it('says it is not in the inbox when the key named is no request’s', async () => {
    renderApp({ path: '/desk?item=r-20261124-999999-zzzz' })
    expect(await screen.findByText('This request is not in the inbox', { selector: '.framed-notice strong' })).toBeInTheDocument()
  })
})

describe('a phone', () => {
  it('goes back to the list from a recent decision', async () => {
    const user = userEvent.setup()
    stubMatchMedia([PHONE])
    renderApp({ path: '/desk?item=decided%3Ae-20261125-0910-0001' })
    await user.click(await screen.findByRole('button', { name: /Inbox/ }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(screen.queryByRole('article')).toBeNull()
  })

  it('goes back to the list from a request that is not in the inbox', async () => {
    const user = userEvent.setup()
    stubMatchMedia([PHONE])
    renderApp({ path: '/desk?item=r-20261124-999999-zzzz' })
    await user.click(await screen.findByRole('button', { name: /Inbox/ }))
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
  })

  it('goes back to the list after a decision is sent', async () => {
    const user = userEvent.setup()
    stubMatchMedia([PHONE])
    const { node } = renderApp()
    await user.click(await screen.findByRole('option', { name: new RegExp(PROPOSAL) }))
    await user.click((await openDecide(PROPOSAL)).getByRole('checkbox', { name: /Approve/ }))
    await user.click(screen.getByRole('button', { name: 'Decide with “Approve”' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    await user.click(await screen.findByRole('button', { name: 'Inbox' }))
    expect(await screen.findByRole('option', { name: new RegExp(QUESTION) })).toBeInTheDocument()
    expect(screen.queryByRole('article')).toBeNull()
  })
})

describe('what a decision given up comes back as', () => {
  it('is a draft on the pile for a decision of a request, and none for a priority', async () => {
    const user = userEvent.setup()
    const entry = {
      kind: 'priority',
      id: 'p1',
      org: 'acme',
      team: 'app',
      itemKey: priorityKey('acme', 'app', 'app#7'),
      itemTitle: 'Task seven',
      text: '',
      draft: { text: 'A note.', choice: null },
      envelope: { body: { id: 'p1', account: 'alice', kind: 'prioritize' }, signer: 'laptop', signature: 'sig' },
      createdAt: '2026-11-27T01:00:00Z',
      attempts: 1,
      phase: 'failed',
      status: 403,
    }
    window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
    renderApp()
    const recent = await handled()
    await user.click(await within(recent).findByRole('button', { name: 'Discard: Task seven' }))
    await waitFor(() => expect(within(recent).queryByRole('button', { name: 'Discard: Task seven' })).toBeNull())
    expect(window.sessionStorage.getItem('agency.drafts') ?? '[]').not.toContain('priority:')
  })
})

describe('the inbox that could not be read', () => {
  it('reads again at once when the button for it is pressed', async () => {
    const user = userEvent.setup()
    const node = createTestNode()
    let reads = 0
    const client = createApiClient(async (request) => {
      if (/\/teams\/[^/]+\/view$/.test(new URL(request.url, 'http://mock.local').pathname)) {
        reads += 1
        return new Response(JSON.stringify({ error: 'The team is not ready.' }), { status: 503, headers: { 'content-type': 'application/json' } })
      }
      return node.handle(request)
    })
    renderApp({ path: '/desk', node, client, enrolled: true, retryDelays: [100, 200, 400, 800, 1500] })
    await screen.findByText('The node could not answer just now. Try again in a moment.', {}, { timeout: 3000 })
    // The reads go on for the waits of the page (3 seconds here) and stop; a press before then only hurries the one that is waiting.
    await new Promise((resolve) => setTimeout(resolve, 3200))
    const before = reads
    await user.click(screen.getByRole('button', { name: 'Load again' }))
    await waitFor(() => expect(reads).toBeGreaterThan(before), { timeout: 500 })
  })
})

describe('the conditions of the inbox', () => {
  it('count an org chosen once, as the choice and not again among the places held', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    await user.click(openMenu('Filter').getByRole('checkbox', { name: 'Lab' }))
    expect(await screen.findByRole('button', { name: 'Filter (1)' })).toBeInTheDocument()
  })
})

describe('what a change of the viewer or of the window does to the page', () => {
  it('lists a change that waits for a signature once the node says it, and opens it by its key', async () => {
    const node = createTestNode()
    let isHeld = false
    const client = createApiClient(async (request) => {
      const response = await node.handle(request)
      if (!isHeld || new URL(request.url, 'http://mock.local').pathname !== '/api/me') return response
      return Response.json({ ...(await response.json()), rootChanges: [CHANGE] })
    })
    renderApp({ path: '/desk?item=sign%3Ac1', node, client, enrolled: true })
    expect(await screen.findByText(/This request is not in the inbox/)).toBeInTheDocument()
    isHeld = true
    await refreshQueries(['me'])
    expect(await screen.findByRole('heading', { level: 2, name: 'Add Carol to the organization' })).toBeInTheDocument()
  })

  it('opens a request as a step of the history when the window has become a phone since the page was drawn', async () => {
    const user = userEvent.setup()
    const listeners = new Set<() => void>()
    let isPhone = false
    Object.defineProperty(window, 'matchMedia', {
      value: (query: string) => ({
        get matches() {
          return query === PHONE && isPhone
        },
        media: query,
        addEventListener: (_event: string, listener: () => void) => listeners.add(listener),
        removeEventListener: (_event: string, listener: () => void) => listeners.delete(listener),
      }),
      configurable: true,
    })
    const { history } = renderApp({ path: PROPOSAL_OPEN })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    act(() => {
      isPhone = true
      listeners.forEach((listener) => listener())
    })
    await user.click(await screen.findByRole('option', { name: new RegExp(QUESTION) }))
    expect(history.location.state).toMatchObject({ agencyOpenedFromList: true })
  })

  it('is reached with j and k from the requests and left again, as they stand in one list', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ rootChanges: [{ ...CHANGE, receivedAt: '2999-01-01T00:00:00Z' }] })
    renderApp({ path: '/desk?item=sign%3Ac1', node, enrolled: true })
    const sign = () => screen.getByRole('option', { name: /Add Carol to/ })
    const rows = () => screen.getAllByRole('option')
    await waitFor(() => expect(rows()).toHaveLength(4))
    expect(rows()[0]).toBe(sign())
    await user.keyboard('j')
    await waitFor(() => expect(rows()[1]).toHaveAttribute('aria-selected', 'true'))
    expect(sign()).toHaveAttribute('aria-selected', 'false')
    await user.keyboard('k')
    await waitFor(() => expect(sign()).toHaveAttribute('aria-selected', 'true'))
  })

  it('keeps the change to sign open when j is pressed and no request is left to move to', async () => {
    const user = userEvent.setup()
    const node = createTestNode({ rootChanges: [CHANGE] })
    const api = createApiClient((request) => node.handle(request))
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: PROPOSAL_TARGET }, title: PROPOSAL, text: 'x' })
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'answer', target: QUESTION_TARGET }, title: QUESTION, text: 'x' })
    await decideAsTestDevice(api, { org: 'acme', team: 'app', answerWith: { kind: 'judge', target: 'app#14' }, title: PENDING, text: 'x' })
    renderApp({ path: '/desk?item=sign%3Ac1', node, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name: 'Add Carol to the organization' })).toBeInTheDocument()
    await user.keyboard('jk')
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(screen.getByRole('heading', { level: 2, name: 'Add Carol to the organization' })).toBeInTheDocument()
  })

  it('shows nothing in the place of the open request on the list screen of a phone while another team is still being read', async () => {
    stubMatchMedia([PHONE])
    const node = createTestNode({ moreOrgs: true })
    const client = createApiClient((request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      return path.includes('/lab/') && path.endsWith('/view') ? new Promise<Response>(() => undefined) : node.handle(request)
    })
    renderApp({ path: '/desk', node, client, enrolled: true })
    expect(await screen.findByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
    expect(document.querySelector('.inbox-item-shape')).toBeNull()
  })

  it('counts a team chosen from an open request once, among the conditions', async () => {
    const user = userEvent.setup()
    renderApp({ path: PROPOSAL_OPEN, moreOrgs: true })
    expect(await screen.findByRole('heading', { level: 2, name: PROPOSAL })).toBeInTheDocument()
    await user.click(screen.getByTitle('Show only this team’s requests'))
    expect(await screen.findByRole('button', { name: 'Filter (1)' })).toBeInTheDocument()
    // Only an org is kept for the next time the desk opens; a team is this page's until it is left.
    const kept = Object.keys(window.localStorage).filter((key) => key.startsWith('agency.orgs.chosen.'))
    expect(kept.map((key) => window.localStorage.getItem(key)).join('')).not.toContain('acme/app')
  })
})
