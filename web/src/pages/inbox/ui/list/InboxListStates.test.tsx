import { QueryClientProvider } from '@tanstack/react-query'
import { act, cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { DecisionEntry, Me } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import type { UnreadTeam } from '@/teams/useTeams'
import type { Team } from '@/api/teams'
import { sampleTeamView, type TeamView } from '@/api/teamview'
import { createQueryClient } from '@/api/queryClient'
import { I18nProvider } from '@/i18n'
import { OutboxProvider } from '@/outbox/OutboxProvider'
import { NO_CONDITIONS, type Conditions } from '../../model/conditions'
import { InboxList, InboxUnread, signWords } from './InboxList'
import { openItems, type DeskItem } from '@/entities/request'
import { openMenu } from '@/test/inboxMenus'
import { controls } from './controls/controls'
import { filterTree } from './narrow/menus'
import type { TroubledTeam } from '@/shared/TeamsUnread'

beforeAll(() => Promise.all([controls.load(), filterTree.load(), signWords.load()]))

// The list of the inbox drawn on its own: the items, the viewer, the conditions and the state of the reads are what each test gives it, so that every line it decides by is read.

const PROPOSAL = 'Add a second frontend agent'
const QUESTION = 'Which database should the app use in production?'
const PENDING = 'Drop support for the old export format?'

const CHANGE = { id: 'c1', org: 'acme', kind: 'addMember', member: 'carol', label: 'Carol', what: 'add member carol (Carol)', receivedAt: '2026-11-24T10:00:00Z' }
const EMPTY = 'No request needs your reply.'
const SIGN_TITLE = 'Add Carol to the organization'

const acme = { id: 'acme', label: 'Acme', isRoot: true, teams: [{ id: 'app', label: 'Kitchen', location: 'local' as const, viewer: 'owner' }] }
const lab = { id: 'lab', label: 'Lab', isRoot: false, teams: [{ id: 'notebook', label: 'Notebook', location: 'local' as const, viewer: 'owner' }] }
const meOf = (orgs = [acme], signs: readonly unknown[] = []): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' }, orgs, funding: [], ...(signs.length === 0 ? {} : { rootChanges: signs }) }) as Me

/** The sample team: the proposal and the question are the viewer's to decide, the pending decision waits for another member; the question and the pending decision each have a reply of the team. */
function itemsOf(): DeskItem[] {
  const reply = { from: 'lead', text: 'A reply.', at: '2026-11-24T12:00:00Z' }
  const view: TeamView = { ...sampleTeamView, requests: sampleTeamView.requests.map((request) => (request.title === PROPOSAL ? request : { ...request, thread: [reply] })) }
  const idOf = (title: string): string => (view.requests.find((request) => request.title === title) as { id: string }).id
  const team: Team = {
    view,
    viewer: 'owner',
    source: { kind: 'local' },
    mine: new Set([idOf(PROPOSAL), idOf(QUESTION)]),
    waitingOnViewer: new Set(),
    relayedFor: new Map(),
    agentParties: new Map(),
    personParties: new Map(),
  }
  return openItems([team])
}

const keyOf = (items: readonly DeskItem[], title: string): string => (items.find((item) => item.request.title === title) as DeskItem).key

interface Shown {
  me?: Me
  items?: readonly DeskItem[]
  selected?: string
  /** What waits for another member is listed unless a test says otherwise. */
  conditions?: Partial<Conditions>
  isLoading?: boolean
  error?: Error | null
  unreadTeams?: readonly UnreadTeam[]
  copies?: readonly TroubledTeam[]
  fold?: { isFolded: boolean; onFold: (isFolded: boolean) => void }
  log?: readonly DecisionEntry[]
}

const copyOf = (label: string, fetchedAt?: string): TroubledTeam => ({ org: 'acme', team: label.toLowerCase(), label, source: { kind: 'replica', triedAt: '2026-11-27T02:00:00Z', errorCode: 'couldNotReach', ...(fetchedAt === undefined ? {} : { fetchedAt }) } })

function spies() {
  const selected: string[] = []
  const orders: Array<readonly string[]> = []
  const changed: Conditions[] = []
  const retried: number[] = []
  return { selected, orders, changed, retried }
}

const clientOf = (log: readonly DecisionEntry[]) =>
  createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/decisions') return Response.json({ entries: log })
    return new Promise<Response>(() => undefined)
  })

const LOGGED: DecisionEntry = { id: 'd1', org: 'acme', team: 'app', kind: 'answer', target: 'r-d1', title: 'A decision of the log', text: '', decidedAt: '2026-11-27T01:00:00Z', state: { kind: 'applied' } }

function list(shown: Shown, seen = spies()) {
  const items = shown.items ?? itemsOf()
  return (
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={clientOf(shown.log ?? [])}>
        <I18nProvider initial="en">
          <OutboxProvider now={Date.now}>
            <InboxList
              me={shown.me ?? meOf()}
              items={items}
              selected={shown.selected}
              onStart={() => undefined}
              onSelect={(key) => void seen.selected.push(key)}
              conditions={{ ...NO_CONDITIONS, hasOthers: true, ...shown.conditions }}
              onConditionsChange={(next) => void seen.changed.push(next)}
              onOrder={(keys) => void seen.orders.push(keys)}
              isLoading={shown.isLoading ?? false}
              error={shown.error ?? null}
              unreadTeams={shown.unreadTeams ?? []}
              copies={shown.copies ?? []}
              isSeen
              onRetry={() => void seen.retried.push(1)}
              fold={shown.fold}
            />
          </OutboxProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
}

async function show(shown: Shown = {}) {
  const seen = spies()
  const view = render(list(shown, seen))
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 30))
  })
  return { ...seen, view, rerender: (next: Shown) => view.rerender(list(next, seen)) }
}

/** The button that folds a group: its heading, not the button of the same kind above the list. */
const headOf = (name: string): HTMLElement | null => Array.from(document.querySelectorAll<HTMLElement>('.inbox-group-head button')).find((head) => head.textContent?.includes(name)) ?? null
const head = (name: string): HTMLElement => headOf(name) as HTMLElement
const cardTitles = (): Array<string | null | undefined> => screen.queryAllByRole('option').map((card) => card.querySelector('.inbox-title')?.textContent)
/** The one list of what waits for the viewer. */
const waitingList = (): HTMLElement | null => screen.queryByRole('listbox', { name: 'Inbox' })
const waitingRows = (): HTMLElement[] => within(waitingList() as HTMLElement).getAllByRole('option')
const signRow = (): HTMLElement => screen.getByRole('option', { name: /Add Carol to/ })
const changeAt = (receivedAt: string) => ({ ...CHANGE, receivedAt })
const results = (): HTMLElement | null => document.querySelector('.inbox-results')
const resultsText = (): string | null | undefined => results()?.textContent
const failureOf = (label: string): UnreadTeam => ({ org: 'lab', team: 'notebook', label, failure: { error: new Error('The node is not ready.'), at: Date.now() } })

afterEach(() => window.localStorage.clear())

describe('the list and its groups', () => {
  it('lists what waits for the viewer as one list, and the others under their heading, the selected one marked', async () => {
    const items = itemsOf()
    await show({ items, selected: keyOf(items, QUESTION) })
    const cards = screen.getAllByRole('option')
    expect(cards.map((card) => card.getAttribute('aria-selected'))).toContain('true')
    expect(screen.getByRole('option', { selected: true })).toHaveTextContent(QUESTION)
    expect(screen.getAllByRole('option', { selected: false })).toHaveLength(2)
    expect(waitingRows()).toHaveLength(2)
    expect(head('Waiting for another member’s reply')).toHaveTextContent('1')
  })

  it('folds a group by its heading, keeps its count, and opens it again by the same heading', async () => {
    const user = userEvent.setup()
    await show()
    expect(screen.getByText(PENDING)).toBeInTheDocument()
    const others = head('Waiting for another member’s reply')
    await user.click(others)
    expect(others).toHaveAttribute('aria-expanded', 'false')
    expect(others).toHaveTextContent('1')
    expect(screen.queryByText(PENDING)).toBeNull()
    await user.click(others)
    expect(others).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByText(PENDING)).toBeInTheDocument()
  })

  it('lists the answers and the signatures that wait in one list, newest first', async () => {
    const shown = await show({ me: meOf([acme], [changeAt('2999-01-01T00:00:00Z')]) })
    expect(waitingRows()).toHaveLength(3)
    expect(waitingRows()[0]).toBe(signRow())
    shown.rerender({ me: meOf([acme], [changeAt('2000-01-01T00:00:00Z')]) })
    expect(waitingRows()[2]).toBe(signRow())
  })

  it('puts a signature after a request that stops a member, where the ones that stop the most come first', async () => {
    await show({ me: meOf([acme], [changeAt('2999-01-01T00:00:00Z')]), conditions: { sort: 'waiting', hasOthers: false } })
    const rows = waitingRows()
    expect(rows.indexOf(screen.getByRole('option', { name: new RegExp(QUESTION) }))).toBeLessThan(rows.indexOf(signRow()))
  })

  it('marks the change to sign that is open', async () => {
    await show({ me: meOf([acme], [CHANGE]), selected: 'sign:c1' })
    expect(signRow()).toHaveAttribute('aria-selected', 'true')
  })

  it('does not mark the change to sign when another is open', async () => {
    const items = itemsOf()
    await show({ me: meOf([acme], [CHANGE]), items, selected: keyOf(items, QUESTION) })
    expect(signRow()).toHaveAttribute('aria-selected', 'false')
  })

  it('names the org of each card only for someone who belongs to more than one', async () => {
    const view = await show({ me: meOf([acme, lab]) })
    expect(document.querySelector('.inbox-card')).toHaveTextContent('Acme / App')
    view.view.unmount()
    await show({ me: meOf([acme]) })
    expect(document.querySelector('.inbox-card')).not.toHaveTextContent('Acme /')
  })

  it('tells the order of what waits, the changes to sign with it, and again when it changes', async () => {
    const items = itemsOf()
    const shown = await show({ items })
    const order = shown.orders.at(-1)
    expect(order?.toSorted()).toEqual(items.filter((item) => item.isMine).map((item) => item.key).toSorted())
    const [first] = items.filter((item) => item.isMine)
    shown.rerender({ items: [first as DeskItem] })
    expect(shown.orders.at(-1)).toEqual([(first as DeskItem).key])
    shown.rerender({ me: meOf([acme], [changeAt('2999-01-01T00:00:00Z')]), items: [first as DeskItem] })
    expect(shown.orders.at(-1)).toEqual(['sign:c1', (first as DeskItem).key])
  })

  it('tells a new order even when its keys would join into the same text as the old one', async () => {
    const [base] = itemsOf()
    const named = (key: string): DeskItem => ({ ...(base as DeskItem), key, isMine: true })
    const shown = await show({ items: [named('a'), named('b')] })
    expect(shown.orders.at(-1)).toEqual(['a', 'b'])
    shown.rerender({ items: [named('ab')] })
    expect(shown.orders.at(-1)).toEqual(['ab'])
  })
})

describe('what waits for another member', () => {
  it('is not listed as given, open or folded to numbers, and nothing says that it is left out as a match', async () => {
    const plain = await show({ conditions: { hasOthers: false } })
    expect(screen.queryByRole('option', { name: /Drop support/ })).toBeNull()
    expect(headOf('Waiting for another member’s reply')).toBeNull()
    expect(document.querySelector('.inbox-applied')).toBeNull()
    plain.view.unmount()
    await show({ conditions: { hasOthers: false }, fold: { isFolded: true, onFold: () => undefined } })
    expect(document.querySelectorAll('.inbox-number')).toHaveLength(2)
    expect(screen.queryByRole('button', { name: PENDING })).toBeNull()
  })

  it('is listed once the filter says so, with a chip that takes it off and no count of matches', async () => {
    const user = userEvent.setup()
    const shown = await show()
    expect(headOf('Waiting for another member’s reply')).toHaveTextContent('1')
    expect(results()).toBeNull()
    expect(screen.getByRole('button', { name: 'Filter (1)' })).toHaveClass('is-on')
    await user.click(screen.getByRole('button', { name: 'Remove Waiting for another member’s reply' }))
    expect(shown.changed).toEqual([NO_CONDITIONS])
  })

  it('is said to be nothing for the viewer when only it is there', async () => {
    await show({ items: itemsOf().map((item) => ({ ...item, isMine: false })), conditions: { hasOthers: false } })
    expect(screen.getByText(EMPTY)).toBeInTheDocument()
    expect(screen.queryAllByRole('option')).toEqual([])
  })
})

describe('what narrows the list', () => {
  it('counts what matches among what the viewer is asked for, the changes to sign with them', async () => {
    await show({ me: meOf([acme], [CHANGE]), conditions: { query: 'database', hasOthers: false } })
    expect(cardTitles()).toEqual([QUESTION])
    expect(resultsText()).toBe('1 of 3 requests match.')
  })

  it('counts a change to sign that matches, and none of the requests', async () => {
    await show({ me: meOf([acme], [CHANGE]), conditions: { query: 'carol', hasOthers: false } })
    expect(waitingRows()).toHaveLength(1)
    expect(waitingRows()[0]).toHaveClass('inbox-sign')
    expect(resultsText()).toBe('1 of 3 requests match.')
  })

  it('counts what waits for others with the rest while it is listed, and does not say that nothing matches when only they do', async () => {
    await show({ me: meOf([acme], [CHANGE]), conditions: { query: 'export' } })
    expect(cardTitles()).toEqual([PENDING])
    expect(resultsText()).toBe('1 of 4 requests match.')
    expect(screen.queryByText('No request matches')).toBeNull()
    expect(screen.queryByText(EMPTY)).toBeNull()
  })

  it('says that nothing matches when only what waits for others would, and it is not listed', async () => {
    const user = userEvent.setup()
    const shown = await show({ conditions: { query: 'export', hasOthers: false } })
    expect(cardTitles()).toEqual([])
    expect(screen.getByText('No request matches')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Remove all conditions' }))
    expect(shown.changed).toEqual([NO_CONDITIONS])
  })

  it('says how many match, and not out of how many, while a team could not be read', async () => {
    await show({ conditions: { query: 'database' }, unreadTeams: [failureOf('Notebook')] })
    expect(resultsText()).toBe('1 request matches.')
  })

  it('says how many match, and not out of how many, while a team is a copy that was never read', async () => {
    await show({ conditions: { query: 'database' }, copies: [copyOf('Notebook')] })
    expect(resultsText()).toBe('1 request matches.')
  })

  it('says how many match, and out of how many, while a team is a copy of an earlier read', async () => {
    await show({ conditions: { query: 'database' }, copies: [copyOf('Notebook', '2026-11-27T01:00:00Z')] })
    expect(resultsText()).toMatch(/^1 of \d+ requests match/)
  })

  it('says how many match for the kind alone, though the kind has no chip', async () => {
    await show({ me: meOf([acme], [CHANGE]), conditions: { kind: 'sign', hasOthers: false } })
    expect(resultsText()).toBe('1 of 3 requests match.')
    expect(screen.queryByRole('button', { name: /^Remove / })).toBeNull()
  })

  it('says how many places and people hold in the name of the button that opens them, and nothing there of the words or the kind, which are in view', async () => {
    const none = await show({ conditions: { query: 'database', kind: 'request', hasOthers: false } })
    expect(screen.getByRole('button', { name: 'Filter' })).not.toHaveClass('is-on')
    none.view.unmount()
    await show({ conditions: { places: ['acme'], froms: [{ org: 'acme', team: 'app', name: 'Lead' }], hasOthers: false } })
    expect(screen.getByRole('button', { name: 'Filter (2)' })).toHaveClass('is-on')
  })
})

describe('what the list says when there is nothing to list', () => {
  const nobody = { items: [] as DeskItem[] }

  it('says that no request waits when every team was read and none holds one', async () => {
    await show(nobody)
    expect(screen.getByText(EMPTY)).toBeInTheDocument()
  })

  it('does not say it while a team is still being read', async () => {
    await show({ ...nobody, isLoading: true })
    expect(screen.queryByText(EMPTY)).toBeNull()
  })

  it('does not say it when the read failed, and says the failure with a button to read again', async () => {
    const user = userEvent.setup()
    const shown = await show({ ...nobody, error: new Error('x') })
    expect(screen.queryByText(EMPTY)).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Read again' }))
    expect(shown.retried).toEqual([1])
  })

  it('does not say it when a team could not be read, as that team may hold requests, and names it', async () => {
    await show({ ...nobody, unreadTeams: [failureOf('Notebook')] })
    expect(screen.queryByText(EMPTY)).toBeNull()
    expect(screen.getByText('The requests of Notebook could not be read')).toBeInTheDocument()
  })

  it('does not say it when a team is a copy that was never read, and says it when the copy was read', async () => {
    const never = await show({ ...nobody, copies: [copyOf('Notebook')] })
    expect(screen.queryByText(EMPTY)).toBeNull()
    never.view.unmount()
    await show({ ...nobody, copies: [copyOf('Notebook', '2026-11-27T01:00:00Z')] })
    expect(screen.getByText(EMPTY)).toBeInTheDocument()
  })

  it('names the org of a team that could not be read when the viewer belongs to more than one, by its label or else by its id', async () => {
    const view = await show({ me: meOf([acme, lab]), unreadTeams: [failureOf('Notebook')] })
    expect(screen.getByText('The requests of Lab / Notebook could not be read')).toBeInTheDocument()
    view.view.unmount()
    await show({ me: meOf([acme, lab]), unreadTeams: [{ ...failureOf('Notebook'), org: 'ghost' }] })
    expect(screen.getByText('The requests of ghost / Notebook could not be read')).toBeInTheDocument()
  })

  it('says that nothing matches, not that nothing waits, when conditions narrow the list', async () => {
    await show({ conditions: { query: 'zzzz' } })
    expect(screen.getByText('No request matches')).toBeInTheDocument()
    expect(screen.queryByText(EMPTY)).toBeNull()
  })

  it('has a quiet skeleton under the requests while another team is still being read, and none when all were', async () => {
    const loading = await show({ isLoading: true })
    expect(document.querySelector('[aria-busy="true"]')).not.toBeNull()
    loading.view.unmount()
    await show({ isLoading: false })
    expect(document.querySelector('[aria-busy="true"]')).toBeNull()
  })

  it('has no skeleton under the requests when there are none yet', async () => {
    await show({ ...nobody, isLoading: true })
    expect(document.querySelector('[aria-busy="true"]')).toBeNull()
  })
})

describe('the list folded to a column of numbers', () => {
  const folded = (onFold: (isFolded: boolean) => void = () => undefined) => ({ isFolded: true, onFold })

  it('numbers the requests of the viewer, the changes to sign and the others, in that order, each named by its title', async () => {
    await show({ me: meOf([acme], [CHANGE]), fold: folded() })
    const numbers = screen.getAllByRole('button', { name: /./ }).filter((button) => button.classList.contains('inbox-number'))
    expect(numbers.map((button) => [button.textContent?.replace(/\s+/g, ''), button.getAttribute('aria-label')])).toEqual([
      ['1', expect.stringMatching(/Add a second frontend agent|Which database/)],
      ['2', expect.stringMatching(/Add a second frontend agent|Which database/)],
      ['3', SIGN_TITLE],
      ['4', PENDING],
    ])
  })

  it('marks the open one, and opens another by its number', async () => {
    const user = userEvent.setup()
    const items = itemsOf()
    const shown = await show({ items, selected: keyOf(items, QUESTION), fold: folded() })
    expect(screen.getByRole('button', { name: QUESTION })).toHaveAttribute('aria-current', 'true')
    expect(screen.getByRole('button', { name: PENDING })).not.toHaveAttribute('aria-current')
    await user.click(screen.getByRole('button', { name: PENDING }))
    expect(shown.selected).toEqual([keyOf(items, PENDING)])
  })

  it('marks new requests and unread replies in the folded list, leaving read requests and signatures unmarked', async () => {
    const items = itemsOf()
    const pending = items.find((item) => item.request.title === PENDING) as DeskItem
    const readOther: DeskItem = { ...pending, key: 'read-other', request: { ...pending.request, title: 'Already read' } }
    window.localStorage.setItem('agency.inbox.seen', JSON.stringify({ [keyOf(items, QUESTION)]: 0, [keyOf(items, PENDING)]: 0, 'read-other': 1 }))
    await show({ me: meOf([acme], [CHANGE]), items: [...items, readOther], selected: keyOf(items, PROPOSAL), fold: folded() })
    const dotted = (name: string | RegExp) => screen.getByRole('button', { name }).querySelector('.inbox-new-dot') !== null
    expect(dotted(QUESTION)).toBe(true)
    expect(dotted(PENDING)).toBe(true)
    expect(dotted('Already read')).toBe(false)
    expect(dotted(PROPOSAL)).toBe(true)
    expect(dotted(SIGN_TITLE)).toBe(false)
  })

  it('narrows to what the conditions match, and has a button that unfolds it', async () => {
    const user = userEvent.setup()
    const folds: boolean[] = []
    await show({ conditions: { query: 'database' }, fold: folded((isFolded) => void folds.push(isFolded)) })
    expect(screen.getAllByRole('button').filter((button) => button.classList.contains('inbox-number'))).toHaveLength(1)
    const unfold = screen.getByRole('button', { name: 'Show the list' })
    expect(unfold).toHaveAttribute('aria-expanded', 'false')
    await user.click(unfold)
    expect(folds).toEqual([false])
  })
})

describe('the button that folds the list', () => {
  it('is there when the list can be folded, and folds it', async () => {
    const user = userEvent.setup()
    const folds: boolean[] = []
    await show({ fold: { isFolded: false, onFold: (isFolded) => void folds.push(isFolded) } })
    const hide = screen.getByRole('button', { name: 'Hide the list' })
    expect(hide).toHaveAttribute('aria-expanded', 'true')
    await user.click(hide)
    expect(folds).toEqual([true])
  })

  it('is not there when the list is a screen of its own', async () => {
    await show()
    expect(screen.queryByRole('button', { name: 'Hide the list' })).toBeNull()
  })
})

describe('the row of the viewer’s own request that others wait for', () => {
  it('says how many wait, under the pointer that their work stands, and is not told quietly', async () => {
    await show({ items: itemsOf().filter((item) => item.request.title === QUESTION) })
    const row = screen.getByRole('option')
    const waits = row.querySelector('.inbox-waiting.is-mine')
    expect(waits).toHaveTextContent('1 participant waits')
    expect(waits).toHaveAttribute('title', 'The work of 1 participant is stopped until you decide')
    expect(row).not.toHaveClass('is-quiet')
  })
})

describe('the row of a request that waits for another member', () => {
  it('says whose reply it waits for, and not how many participants wait', async () => {
    const pending = itemsOf().find((item) => item.request.title === PENDING) as DeskItem
    await show({ items: [{ ...pending, request: { ...pending.request, to: 'Frontend' } }] })
    const row = screen.getByRole('option')
    expect(row).toHaveTextContent(/Waiting for Frontend/)
    expect(row).toHaveClass('is-quiet')
    expect(row.querySelector('.inbox-waiting.is-mine')).toBeNull()
    expect(row).not.toHaveTextContent(/waiting$|participants? waits?/)
  })

  it('says another member where the node names nobody', async () => {
    const pending = itemsOf().find((item) => item.request.title === PENDING) as DeskItem
    await show({ items: [pending] })
    expect(screen.getByRole('option')).toHaveTextContent('Waiting for another member’s reply')
  })
})

describe('the count of posts on the row of a request', () => {
  it('is said from the first reply on, and not for the explanation alone', async () => {
    const question = itemsOf().find((item) => item.request.title === QUESTION) as DeskItem
    await show({ items: [question] })
    expect(screen.getByRole('option')).toHaveTextContent('2 posts')
    cleanup()
    await show({ items: [{ ...question, request: { ...question.request, thread: [] } }] })
    expect(screen.getByRole('option')).not.toHaveTextContent(/[0-9] posts?/)
  })
})

describe('the open request among the cards', () => {
  it('opens the request of a card, and the change to sign of its own', async () => {
    const user = userEvent.setup()
    const items = itemsOf()
    const shown = await show({ me: meOf([acme], [CHANGE]), items })
    await user.click(screen.getByRole('option', { name: new RegExp(PENDING) }))
    await user.click(signRow())
    expect(shown.selected).toEqual([keyOf(items, PENDING), 'sign:c1'])
  })
})

describe('the list when what it was given changes', () => {
  it('lists a change to sign that arrives with the viewer after the list was drawn', async () => {
    const shown = await show({ me: meOf([acme]) })
    expect(document.querySelectorAll('.inbox-sign')).toHaveLength(0)
    shown.rerender({ me: meOf([acme], [CHANGE]) })
    expect(document.querySelectorAll('.inbox-sign')).toHaveLength(1)
  })

  it('keeps an unseen dot until the same request stays open for 1.2 seconds after loading', async () => {
    const items = itemsOf()
    const loading = await show({ items, isLoading: true })
    expect(window.localStorage.getItem('agency.inbox.seen')).toBeNull()
    const selected = keyOf(items, QUESTION)
    const dot = () => screen.getByRole('option', { name: /Which database/ }).querySelector('.inbox-new-dot')
    vi.useFakeTimers()
    try {
      loading.rerender({ items, selected, isLoading: false })
      act(() => vi.advanceTimersByTime(1199))
      expect(dot()).toBeInTheDocument()
      loading.rerender({ items, isLoading: false })
      act(() => vi.advanceTimersByTime(1200))
      expect(dot()).toBeInTheDocument()
      loading.rerender({ items, selected, isLoading: false })
      act(() => vi.advanceTimersByTime(1200))
      expect(dot()).toBeNull()
      expect(Object.keys(JSON.parse(window.localStorage.getItem('agency.inbox.seen') ?? '{}'))).toEqual([selected])
    } finally {
      vi.useRealTimers()
    }
  })

  it('opens again a group folded before the words were typed, while there are words, and folds it again without them', async () => {
    const user = userEvent.setup()
    const shown = await show({})
    await user.click(head('Waiting for another member’s reply'))
    expect(screen.queryByRole('option', { name: /Drop support/ })).toBeNull()
    shown.rerender({ conditions: { query: 'export' } })
    expect(screen.getByRole('option', { name: /Drop support/ })).toBeInTheDocument()
    shown.rerender({})
    expect(screen.queryByRole('option', { name: /Drop support/ })).toBeNull()
  })
})

describe('the list and the groups that are there only when they hold something', () => {
  it('has no list of what waits when nothing is the viewer’s, and no group of others when everything is', async () => {
    const items = itemsOf()
    const others = await show({ items: items.map((item) => ({ ...item, isMine: false })) })
    expect(waitingList()).toBeNull()
    expect(head('Waiting for another member’s reply')).toHaveTextContent('3')
    others.view.unmount()
    await show({ items: items.filter((item) => item.isMine) })
    expect(headOf('Waiting for another member’s reply')).toBeNull()
    expect(waitingRows()).toHaveLength(2)
  })

  it('says nothing is empty or unmatched while there is something to list', async () => {
    await show()
    expect(screen.queryByText(EMPTY)).toBeNull()
    expect(screen.queryByText('No request matches')).toBeNull()
  })
})

describe('what was handled, at the end of the list', () => {
  it('is folded as given, and unfolds and folds with its heading', async () => {
    const user = userEvent.setup()
    await show({ log: [LOGGED] })
    expect(screen.queryByText('A decision of the log')).toBeNull()
    expect(head('Handled')).toHaveTextContent('1')
    await user.click(head('Handled'))
    expect(await screen.findByText('A decision of the log')).toBeInTheDocument()
    await user.click(head('Handled'))
    expect(screen.queryByText('A decision of the log')).toBeNull()
  })

  it('stands after the requests that wait for another member, which stand after what waits for the viewer', async () => {
    await show({ me: meOf([acme], [CHANGE]), log: [LOGGED] })
    const names = Array.from(document.querySelectorAll('.inbox-group-head button')).map((button) => button.textContent)
    expect(names).toEqual(['Waiting for another member’s reply1', 'Handled1'])
    expect((waitingList() as HTMLElement).compareDocumentPosition(head('Handled'))).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
  })

  it('is there below the calm picture when nothing waits', async () => {
    await show({ items: [], log: [LOGGED] })
    expect(screen.getByText(EMPTY)).toBeInTheDocument()
    expect(head('Handled')).toBeInTheDocument()
  })
})

describe('the controls over a list that could not be read', () => {
  const filter = () => screen.queryByRole('button', { name: /^Filter/ })

  it('are not there with nothing to narrow', async () => {
    await show({ items: [], error: new Error('x') })
    expect(filter()).toBeNull()
  })

  it('stay while requests are listed, and while only a change to sign is', async () => {
    const withRequests = await show({ error: new Error('x') })
    expect(filter()).not.toBeNull()
    withRequests.view.unmount()
    await show({ items: [], me: meOf([acme], [CHANGE]), error: new Error('x') })
    expect(filter()).not.toBeNull()
  })
})

describe('the menu of the filter in the list', () => {
  it('has each one that raised a request once, the ones that wait for another member with them', async () => {
    const items = itemsOf()
    await show({ items })
    const raisers = [...new Set(items.map((item) => item.drafter?.label ?? item.request.from))]
    const names = openMenu('Filter (1)').getAllByRole('checkbox').map((box) => box.closest('label')?.querySelector('.pick-name')?.textContent)
    expect(names.filter((name) => name !== 'Kitchen' && name !== 'Also show what waits for another member').toSorted()).toEqual(raisers.toSorted())
  })

  it('does not say out of how many while the read failed', async () => {
    await show({ conditions: { query: 'database' }, error: new Error('x') })
    expect(resultsText()).toBe('1 request matches.')
  })
})

describe('the list in place of the requests before any is read', () => {
  const inList = (error: Error | null) => (
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={clientOf([])}>
        <I18nProvider initial="en">
          <InboxUnread isNoneOpen={false} error={error} onRetry={() => undefined} />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>
  )

  it('is a skeleton while no read has failed', () => {
    render(inList(null))
    expect(screen.queryByRole('alert')).toBeNull()
    expect(document.querySelector('[aria-busy="true"]')).not.toBeNull()
  })

  it('is the failure, with a button to read again, once one has', () => {
    render(inList(new Error('x')))
    expect(screen.getByRole('alert')).toHaveTextContent('Requests could not be read')
    expect(screen.getByRole('button', { name: 'Read again' })).toBeInTheDocument()
  })
})
