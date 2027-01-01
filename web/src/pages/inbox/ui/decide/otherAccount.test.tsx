import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent, { type UserEvent } from '@testing-library/user-event'
import type { Me } from '@/api/clientApi'
import type { TeamView } from '@/api/teamview'
import * as envelope from '@/device/envelope'
import { openComments, openDecide } from '@/test/inboxMenus'
import { playPopovers } from '@/test/popovers'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode, testKeyStore } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'
import { warmInbox, warmTalkPages } from '@/test/warmPages'
import { HELD_MS } from '../run/useHeldBack'

// An answer is signed for the account that gave it, and for no other: whichever way it was given, nothing is signed once another account is on the page.

beforeAll(async () => { await Promise.all([warmInbox(), warmTalkPages(), import('../side/RequestSide')]) })
beforeEach(() => {
  playPopovers()
  vi.useFakeTimers({ shouldAdvanceTime: true })
})
afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const { signEnvelope } = envelope
const PROPOSAL = 'Add a second frontend agent'
const BESIDE = `/talk?request=${encodeURIComponent('acme:app:r-20261124-113000-c3d4')}`
const ASKED = 'Decide on “Approve”?'
/** Longer than an option that was pressed needs to be the answer. */
const PRESSED = 300
/** Long enough for the page to be drawn for the account that was read. */
const DRAWN = 50
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

/** The page of alice, on which another account can sign in, over a node whose reading of the team can be held back. */
async function open(path: string, confirmBefore = false) {
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
  const node = createTestNode()
  const handle = node.handle.bind(node)
  let viewer = 'alice'
  let reading: Promise<void> = Promise.resolve()
  let isRead = false
  let context: string | undefined
  vi.spyOn(node, 'handle').mockImplementation(async (request) => {
    const { pathname } = new URL(request.url)
    if (pathname.endsWith('/teams/app/view')) {
      isRead = true
      await reading
    }
    const response = await handle(request)
    if (pathname.endsWith('/teams/app/view') && context !== undefined) {
      const body = (await response.json()) as { view: TeamView }
      return Response.json({ ...body, view: { ...body.view, requests: body.view.requests.map((one) => (one.title === PROPOSAL ? { ...one, context } : one)) } })
    }
    if (pathname !== '/api/me') return response
    const me = (await response.json()) as Me
    return Response.json({ ...me, account: { ...me.account, id: viewer } })
  })
  const sign = vi.spyOn(envelope, 'signEnvelope')
  renderApp({ path, node, keyStore: testKeyStore(), confirmBefore })
  return {
    user,
    node,
    sign,
    /** The page stands, and reads that it has this viewer now, as after a sign-in in another tab. */
    signInAs: async (account: string): Promise<void> => {
      viewer = account
      await refreshQueries(['me'])
      await pass(DRAWN)
    },
    changeRequest: async (): Promise<void> => {
      context = 'It costs twice as much.'
      await refreshQueries()
    },
    /** Holds the last reading before the signature back, and answers how to wait for it and how to let it go. */
    holdReading: () => {
      let letGo: () => void = () => undefined
      reading = new Promise((resolve) => { letGo = resolve })
      isRead = false
      return { began: () => waitFor(() => expect(isRead).toBe(true)), end: () => act(async () => letGo()) }
    },
  }
}

type Page = Awaited<ReturnType<typeof open>>
const beside = async () => within(await screen.findByRole('complementary', { name: PROPOSAL }))
const oneByOne = async () => within(await screen.findByRole('dialog', { name: 'One by one' }))

async function startOneByOne(user: UserEvent) {
  await user.click(await screen.findByRole('button', { name: 'One by one' }))
  const run = await oneByOne()
  for (let turn = 0; turn < 3 && run.queryByRole('heading', { level: 2, name: PROPOSAL }) === null; turn += 1) await user.click(await run.findByRole('button', { name: /^Skip/ }))
  await run.findByRole('button', { name: /Approve/ })
  return run
}

interface Way {
  path: string
  /** Everything up to the press that gives the answer. */
  prepare: (page: Page) => Promise<() => Promise<void>>
  /** How long an answer given that way is held back. */
  held: number
}

const WAYS: Record<string, Way> = {
  'a decision on the request itself': {
    path: PROPOSAL_OPEN,
    held: 0,
    prepare: async ({ user }) => {
      const box = await openDecide(PROPOSAL)
      await user.click(box.getByRole('checkbox', { name: /Approve/ }))
      return () => user.click(box.getByRole('button', { name: 'Decide with “Approve”' }))
    },
  },
  'a comment on the request itself': {
    path: PROPOSAL_OPEN,
    held: 0,
    prepare: async ({ user }) => {
      const drawer = await openComments(PROPOSAL)
      await user.type(drawer.getByRole('textbox', { name: 'Comment' }), 'A question.')
      return () => user.click(drawer.getByRole('button', { name: 'Send a comment' }))
    },
  },
  'a decision beside a conversation': {
    path: BESIDE,
    held: 0,
    prepare: async ({ user }) => {
      const side = await beside()
      await user.click(await side.findByRole('checkbox', { name: /Approve/ }))
      return () => user.click(side.getByRole('button', { name: 'Decide with “Approve”' }))
    },
  },
  'a decision one by one': {
    path: '/desk',
    held: HELD_MS,
    prepare: async ({ user }) => {
      const run = await startOneByOne(user)
      return async () => {
        await user.click(run.getByRole('button', { name: /Approve/ }))
        await pass(PRESSED)
      }
    },
  },
  'a comment one by one': {
    path: '/desk',
    held: 0,
    prepare: async ({ user }) => {
      const run = await startOneByOne(user)
      await user.click(run.getByRole('button', { name: /^Comments/ }))
      await user.type(await run.findByRole('textbox', { name: 'Comment' }), 'A question.')
      return () => user.click(run.getByRole('button', { name: 'Send a comment' }))
    },
  },
}
const ways = Object.entries(WAYS)

/** Nothing was signed, nothing goes out later, and nothing says that it did. */
async function expectNothingSigned({ node, sign }: Page) {
  await pass(HELD_MS + 3_000)
  expect(sign).not.toHaveBeenCalled()
  expect(node.decisions()).toHaveLength(0)
  expect(screen.queryByText('Decided on “Approve”')).not.toBeInTheDocument()
  expect(window.localStorage.getItem('agency.outbox')).toBeNull()
}

describe('an answer, with another account on the page before it is signed', () => {
  it.each(ways)('%s is not signed where the account changes during the last reading of the request', async (_, { path, prepare, held }) => {
    const page = await open(path)
    const press = await prepare(page)
    const reading = page.holdReading()
    await press()
    await pass(held)
    await reading.began()
    await page.signInAs('bob')
    await reading.end()
    // That it was not sent is said, and not that the request waits no longer: it may wait for the other account. What was given one by one is kept to be told to its own account.
    if (held === 0) expect(await screen.findByText(/Could not send\./)).toBeInTheDocument()
    expect(screen.queryByText(/no longer waits/)).not.toBeInTheDocument()
    await expectNothingSigned(page)
  })

  it.each(ways)('%s is signed for its account where that stays, read once more meanwhile', async (_, { path, prepare, held }) => {
    const page = await open(path)
    const press = await prepare(page)
    const reading = page.holdReading()
    await press()
    await pass(held)
    await reading.began()
    await page.signInAs('alice')
    await reading.end()
    await waitFor(() => expect(page.node.decisions()).toHaveLength(1))
    expect(page.sign.mock.calls.map(([, , { account }]) => account)).toEqual(['alice'])
  })

  it('is not signed where the account changes in the five seconds of one by one, which end with the page of its account', async () => {
    const page = await open('/desk')
    const press = await (WAYS['a decision one by one'] as Way).prepare(page)
    await press()
    await page.signInAs('bob')
    await expectNothingSigned(page)
    expect(screen.queryByRole('dialog', { name: 'One by one' })).not.toBeInTheDocument()
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
  })

  it('is not signed where the account changes while the option is drawn as pressed', async () => {
    const page = await open('/desk')
    const run = await startOneByOne(page.user)
    await page.user.click(run.getByRole('button', { name: /Approve/ }))
    await page.signInAs('bob')
    await expectNothingSigned(page)
    expect(screen.getByRole('option', { name: new RegExp(PROPOSAL) })).toBeInTheDocument()
  })

  it('waits for its own account where that had signed it already, and goes out once it is back', async () => {
    const page = await open(PROPOSAL_OPEN)
    const press = await (WAYS['a decision on the request itself'] as Way).prepare(page)
    let signed: () => void = () => undefined
    const device = new Promise<void>((resolve) => { signed = resolve })
    page.sign.mockImplementationOnce(async (...args) => {
      await device
      return signEnvelope(...args)
    })
    await press()
    await waitFor(() => expect(page.sign).toHaveBeenCalledOnce())
    await page.signInAs('bob')
    await act(async () => signed())
    await pass(HELD_MS)
    expect(page.node.decisions()).toHaveLength(0)
    expect(screen.queryByText('Decided on “Approve”')).not.toBeInTheDocument()
    await page.signInAs('alice')
    await waitFor(() => expect(page.node.decisions()).toHaveLength(1))
    expect(page.sign.mock.calls.map(([, , { account }]) => account)).toEqual(['alice'])
  })

  it('is not offered to another account to be sent again one by one', async () => {
    const page = await open('/desk')
    const press = await (WAYS['a decision one by one'] as Way).prepare(page)
    page.sign.mockRejectedValueOnce(new Error('Declined'))
    await press()
    await pass(HELD_MS)
    await (await oneByOne()).findByRole('button', { name: 'Send again' })
    page.sign.mockClear()
    await page.signInAs('bob')
    expect(screen.queryByRole('button', { name: 'Send again' })).not.toBeInTheDocument()
    await expectNothingSigned(page)
  })
})

describe('the confirmation of an answer, with another account on the page', () => {
  it.each([
    ['on the request itself', 'a decision on the request itself'],
    ['beside a conversation', 'a decision beside a conversation'],
  ])('ends %s, and signs nothing', async (_, way) => {
    const { path, prepare } = WAYS[way] as Way
    const page = await open(path, true)
    await (await prepare(page))()
    await screen.findByRole('alertdialog', { name: ASKED })
    await page.signInAs('alice')
    expect(screen.getByRole('alertdialog', { name: ASKED })).toBeInTheDocument()
    await page.signInAs('bob')
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    await expectNothingSigned(page)
  })

  it('ends one by one, where one is asked for after a changed request was read, and signs nothing', async () => {
    const page = await open('/desk')
    const run = await startOneByOne(page.user)
    await page.changeRequest()
    await page.user.click(await run.findByRole('button', { name: 'I have read it' }))
    await page.user.click(run.getByRole('button', { name: /Approve/ }))
    await pass(PRESSED)
    await screen.findByRole('alertdialog', { name: ASKED })
    await page.signInAs('alice')
    expect(screen.getByRole('alertdialog', { name: ASKED })).toBeInTheDocument()
    await page.signInAs('bob')
    await waitFor(() => expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument())
    // Nothing changed in the request since it was read, and nothing says so.
    expect(screen.queryByText(/has changed/)).not.toBeInTheDocument()
    await expectNothingSigned(page)
  })
})
