import { QueryClientProvider } from '@tanstack/react-query'
import { act, cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, SIGN_IN_AGAIN } from '@/api/client'
import type { DecisionEntry, Envelope, Me, Message, Signed } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { isFailedAnswer } from '@/entities/request'
import { I18nProvider } from '@/i18n'
import { loadOutbox, OUTBOX_STORAGE_KEY, OutboxProvider, type KeptDecision, type KeptMessage } from '@/entities/outbox'
import { decidedKeyOf } from '../../model/decided'
import { NO_CONDITIONS, type Conditions } from '../../model/conditions'
import { decisionRows, RecentDecisions } from './RecentDecisions'
import { FailedAnswerRows } from './FailedAnswerRows'

beforeAll(() => decisionRows.load())

// The group of the recent decisions drawn on its own: the log the node answers and the decisions this browser keeps are what each test sets, so that every line the group decides by is read.

const ME: Me = {
  account: { id: 'alice', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' },
  orgs: [
    {
      id: 'acme',
      label: 'Acme',
      isRoot: true,
      teams: [
        { id: 'app', label: 'Kitchen', location: 'local', viewer: 'owner' },
        { id: 'site', label: 'Garden', location: 'local', viewer: 'owner' },
      ],
    },
  ],
  funding: [],
}

const logged = (id: string, change: Partial<DecisionEntry> = {}): DecisionEntry => ({
  id,
  org: 'acme',
  team: 'app',
  kind: 'answer',
  target: `r-${id}`,
  title: `Title ${id}`,
  text: '',
  decidedAt: '2026-11-27T01:00:00Z',
  state: { kind: 'applied' },
  ...change,
})

/** A decision of the log the node kept no title for. */
const untitled = (id: string, change: Partial<DecisionEntry> = {}): DecisionEntry => {
  const entry = logged(id, change)
  delete entry.title
  return entry
}

const ENVELOPE_KINDS = { answer: 'answer', priority: 'prioritize', ticket: 'createTicket' } as const
const inThirtySeconds = (): string => new Date(Date.now() + 30_000).toISOString()

const kept = (id: string, change: Partial<KeptDecision> = {}): KeptDecision => {
  const kind = change.kind ?? 'answer'
  return {
    kind,
    id,
    org: 'acme',
    team: 'app',
    itemKey: `acme:app:r-${id}`,
    itemTitle: `Kept ${id}`,
    text: '',
    draft: { text: '', choice: null },
    envelope: { body: { id, account: 'alice', kind: ENVELOPE_KINDS[kind] }, signer: 'laptop', signature: 'sig' } as unknown as Signed<Envelope>,
    createdAt: '2026-11-27T01:00:00Z',
    attempts: 1,
    phase: 'retrying',
    nextAt: inThirtySeconds(),
    ...change,
  }
}

const failed = (id: string, change: Partial<KeptDecision> = {}): KeptDecision => kept(id, { phase: 'failed', ...change })

const signedMessage = { body: { id: 'm-1', org: 'acme', team: 'app', to: 'lead', text: 'Hello', account: 'alice', at: '2026-11-27T01:00:00Z' }, signer: 'laptop', signature: 'sig' } as unknown as Signed<Message>
const failedMessage: KeptMessage = {
  kind: 'message',
  id: 'm-1',
  org: 'acme',
  team: 'app',
  itemKey: 'message:acme:app:m-1',
  itemTitle: 'Message to Lead',
  text: 'Hello',
  draft: { text: 'Hello', choice: null },
  signed: signedMessage,
  talkWith: 'lead',
  agentLabel: 'Lead',
  createdAt: '2026-11-27T01:00:00Z',
  attempts: 1,
  phase: 'failed',
}

interface Shown {
  log?: readonly DecisionEntry[]
  kept?: ReadonlyArray<KeptDecision | KeptMessage>
  conditions?: Partial<Conditions>
  /** Unfolded when it is left out; `undefined` is a viewer who has neither folded nor unfolded it. */
  isFolded?: boolean | undefined
  selected?: string
  /** The clock the outbox goes by: a time long past keeps a waiting decision from being tried again while the test reads it. */
  now?: () => number
  /** The node takes no decision, as the sign-in is gone: said once the log and the viewer have been read, since a call that works says the sign-in holds. */
  isSignInGone?: boolean
}

/** The group over a node that answers the log and the viewer and holds every other call, with the outbox kept in the browser as the test says. Settled once the log has been read and drawn. */
async function show(shown: Shown = {}): Promise<{ folds: () => boolean[]; opened: () => string[] }> {
  window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify(shown.kept ?? []))
  const failedAnswers = shown.kept?.filter(isFailedAnswer) ?? []
  const folds: boolean[] = []
  const opened: string[] = []
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/decisions') return Response.json({ entries: shown.log ?? [] })
    if (path === '/api/me') return Response.json(ME)
    if (shown.isSignInGone === true && request.method === 'POST') {
      await new Promise((resolve) => setTimeout(resolve, 30))
      return Response.json({ error: SIGN_IN_AGAIN }, { status: 401 })
    }
    return new Promise<Response>(() => undefined)
  })
  render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial="en">
          <OutboxProvider now={shown.now ?? Date.now}>
            {failedAnswers.length === 0 ? null : <FailedAnswerRows me={ME} entries={failedAnswers} />}
            <RecentDecisions
              me={ME}
              conditions={{ ...NO_CONDITIONS, ...shown.conditions }}
              isFolded={'isFolded' in shown ? shown.isFolded : false}
              onFold={(isFolded) => void folds.push(isFolded)}
              selected={shown.selected}
              onOpen={(key) => opened.push(key)}
            />
          </OutboxProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 80))
  })
  return { folds: () => folds, opened: () => opened }
}

afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

const group = (): HTMLElement | null => screen.queryByRole('region', { name: 'Handled' })
const rows = (): HTMLElement[] => within(group() as HTMLElement).queryAllByRole('listitem')
const titles = (): string[] => rows().map((row) => row.querySelector('.decided-title')?.textContent ?? '')
const answerOf = (row: HTMLElement): string | undefined => row.querySelector('.decided-answer')?.textContent ?? undefined
const detailsOf = (row: HTMLElement): string[] => Array.from(row.querySelectorAll('.decided-detail')).map((detail) => detail.textContent ?? '')

const PRIORITY_NAMES = [
  ['highest', 'Highest'],
  ['high', 'High'],
  ['medium', 'Medium'],
  ['low', 'Low'],
  ['deferred', 'Deferred'],
] as const

describe('a decision of the log that sets a priority', () => {
  it.each(PRIORITY_NAMES)('names the priority %s by its word', async (choice, name) => {
    await show({ log: [logged('p', { kind: 'prioritize', target: 'app#7', choice })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe(`Set the priority of app#7 to ${name}.`)
  })

  it('says it cleared the priority, and tells a priority the page has no word for as the node kept it', async () => {
    await show({ log: [logged('a', { kind: 'prioritize', target: 'app#7', choice: 'none' }), logged('b', { kind: 'prioritize', target: 'app#8', choice: 'urgent' })] })
    expect(rows().map(answerOf)).toEqual(['Cleared the priority of app#7.', 'Set the priority of app#8 to urgent.'])
  })

  it('says nothing of a priority with no choice, and never that something was chosen', async () => {
    await show({ log: [logged('p', { kind: 'prioritize', target: 'app#7' })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe('')
  })
})

describe('a decision of the log that makes a task', () => {
  it.each(PRIORITY_NAMES)('says it is a new task with the priority %s', async (choice, name) => {
    await show({ log: [logged('t', { kind: 'createTicket', choice })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe(`A new task, priority ${name}.`)
  })

  it('says only that it is a new task when it had no priority the page names', async () => {
    await show({ log: [logged('a', { kind: 'createTicket' }), logged('b', { kind: 'createTicket', choice: 'urgent' })] })
    expect(rows().map(answerOf)).toEqual(['A new task.', 'A new task.'])
  })
})

describe('a decision of the log that answers a request', () => {
  it('says the option chosen by its label, and the words after it, with one space between', async () => {
    await show({ log: [logged('a', { choice: 'free', choiceLabel: 'Free plan', text: 'Thanks' })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe('Chose “Free plan”. Thanks')
    expect(rows()[0]?.querySelector('.decided-top time')).toBeVisible()
  })

  it('says the option chosen by its key when it has no label, and leaves out the space when there are no words', async () => {
    await show({ log: [logged('a', { choice: 'free' })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe('Chose “free”.')
  })

  it('says only the words when no option was chosen', async () => {
    await show({ log: [logged('a', { text: 'Thanks' })] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe('Thanks')
    expect(rows()[0]?.querySelector('b')).toBeNull()
  })

  it('says nothing when it has neither', async () => {
    await show({ log: [logged('a')] })
    expect(answerOf(rows()[0] as HTMLElement)).toBe('')
  })

  it('draws a plain row with the class of a row, one the node refused as failed, and the one opened beside the list as open', async () => {
    const refused = logged('r', { state: { kind: 'refused', message: 'Taken.' } })
    await show({ log: [logged('a'), refused, logged('o')], selected: decidedKeyOf('o') })
    expect(rows().map((row) => row.className)).toEqual(['decided', 'decided is-failed', 'decided is-open'])
    expect(rows()[2]?.querySelector('button')).toHaveAttribute('aria-current', 'true')
    expect(rows()[0]?.querySelector('button')).not.toHaveAttribute('aria-current')
  })

  it('marks a refused row that is open as both', async () => {
    await show({ log: [logged('r', { state: { kind: 'refused', message: 'Taken.' } })], selected: decidedKeyOf('r') })
    expect(rows()[0]?.className).toBe('decided is-failed is-open')
  })

  it('says in its own words that nobody can know whether a decision took effect, and quotes the node for any other reason', async () => {
    const cutShort = { kind: 'refused', message: 'The node stopped.', code: 'envelopeCutShort' } as const
    await show({ log: [logged('c', { state: cutShort }), logged('t', { kind: 'prioritize', choice: 'high', state: cutShort }), logged('r', { state: { kind: 'refused', message: 'Taken.' } })] })
    const ours = 'The team’s node stopped while it was applying this, so it may or may not have taken effect. Check how it stands now before you decide again.'
    expect(rows().map((row) => row.querySelector('.decided-detail')?.textContent)).toEqual([ours, ours, 'The node did not accept it: “Taken.”'])
    expect(rows().map((row) => row.querySelector('.decided-tag')?.textContent)).toEqual(['Not known if it took effect', 'Not known if it took effect', 'Could not be sent'])
  })

  it('says whom the decision was made for, only when the node names one', async () => {
    const relay = { id: 'seat-1', label: 'Carol' }
    await show({ log: [logged('a', { relayedFor: relay }), logged('b', { relayedFor: { ...relay, label: '   ' } }), logged('c')] })
    expect(rows().map((row) => Array.from(row.querySelectorAll('.decided-meta span')).map((span) => span.textContent))).toEqual([['Kitchen', 'Answered for Carol.'], ['Kitchen'], ['Kitchen']])
  })

  it('opens a decision by its key from the title', async () => {
    const { opened } = await show({ log: [logged('a')] })
    await userEvent.setup().click(within(rows()[0] as HTMLElement).getByRole('button', { name: 'Title a' }))
    expect(opened()).toEqual([decidedKeyOf('a')])
  })
})

describe('a decision kept in this browser that the node has not taken', () => {
  it('keeps the answer on its way in Handled, and a stopped answer among what waits', async () => {
    await show({ kept: [kept('w'), failed('f', { status: 409, reason: 'Taken.' })] })
    expect(titles()).toEqual(['Kept w'])
    expect(document.querySelector('.failed-answer-rows summary')).toHaveTextContent('Kept f')
  })

  it('says when it is tried next, and that it is tried at once when that time has passed', async () => {
    await show({ kept: [kept('soon')] })
    expect(detailsOf(rows()[0] as HTMLElement)).toEqual(['Not sent yet. Next try in under a minute.'])
  })

  it('says it is tried again now when its time has come', async () => {
    await show({ kept: [kept('due', { nextAt: '2026-11-27T01:00:30Z' })], now: () => 0 })
    expect(detailsOf(rows()[0] as HTMLElement)).toEqual(['Not sent yet. Trying again now.'])
  })

  it('tells the option chosen, then the words, of an answer', async () => {
    await show({ kept: [kept('a', { chosenLabel: 'Free plan', text: 'Thanks' }), kept('b', { chosenLabel: 'Paid plan' })] })
    expect(rows().map(answerOf)).toEqual(['Chose “Free plan”. Thanks', 'Chose “Paid plan”.'])
  })

  it('tells an answer with no option chosen as a comment only, with its words', async () => {
    await show({ kept: [kept('a', { text: 'Thanks' }), kept('b')] })
    expect(rows().map(answerOf)).toEqual(['Only a comment Thanks', 'Only a comment'])
  })

  it('tells a failed priority that has a label as an answer, and one that has none by no answer at all', async () => {
    await show({ kept: [failed('a', { kind: 'priority', chosenLabel: 'High', status: 403 }), failed('b', { kind: 'priority', status: 403 })] })
    expect(rows().map(answerOf)).toEqual(['Chose “High”.', undefined])
  })

  it('tells a decision that was refused with the node’s lead, the node’s reason, and what discarding gives back', async () => {
    await show({ kept: [failed('a', { chosenLabel: 'Paid plan', status: 409, reason: 'Already decided.' })] })
    const row = document.querySelector<HTMLElement>('.failed-answer-rows details') as HTMLElement
    await userEvent.click(row.querySelector('summary') as HTMLElement)
    expect(detailsOf(row)).toEqual([
      'The node refused the decision.',
      'The node did not accept it: “Already decided.”',
      'Discarding it puts the request back in the list, with what you wrote.',
    ])
    expect(within(row).getByRole('button', { name: 'Discard: Kept a' })).toBeInTheDocument()
    expect(group()).toBeNull()
  })

  it('tells one that is too old to send by that and by nothing of the node, and the answer it gives back', async () => {
    await show({ kept: [failed('a', { isExpired: true, status: 409, reason: 'Already decided.' })] })
    const row = document.querySelector<HTMLElement>('.failed-answer-rows details') as HTMLElement
    await userEvent.click(row.querySelector('summary') as HTMLElement)
    expect(detailsOf(row)).toEqual([
      'This decision was signed more than seven days ago. Discard it and decide again.',
      'Discarding it gives back what you wrote.',
    ])
  })

  it('says of an answer and of a priority that may have taken effect only that nobody can know, never that it was refused or not sent', async () => {
    const cutShort = { status: 409, reason: 'The node stopped.', code: 'envelopeCutShort' }
    await show({ kept: [failed('a', cutShort), failed('p', { kind: 'priority', ...cutShort })] })
    const row = document.querySelector<HTMLElement>('.failed-answer-rows details') as HTMLElement
    expect(row.querySelector('.failed-answer-label')).toHaveTextContent('Not known if it took effect')
    await userEvent.click(row.querySelector('summary') as HTMLElement)
    const ours = 'The team’s node stopped while it was applying this, so it may or may not have taken effect. Check how it stands now before you decide again.'
    expect(detailsOf(row)).toEqual([ours, 'Discarding it gives back what you wrote.'])
    expect(rows()[0]?.querySelector('.decided-tag')).toHaveTextContent('Not known if it took effect')
    expect(detailsOf(rows()[0] as HTMLElement)).toEqual([ours])
  })

  it('gives a failed priority the words of the refusals of a priority, and no note of a request put back', async () => {
    await show({
      kept: [
        failed('a', { kind: 'priority', status: 404 }),
        failed('b', { kind: 'priority', status: 403 }),
        failed('c', { kind: 'priority', status: 400, code: 'newerDecisionApplied' }),
        failed('d', { kind: 'priority', status: 400, reason: 'No title.' }),
      ],
    })
    expect(rows().map((row) => detailsOf(row))).toEqual([
      ['The node refused the decision.', 'The team’s harness cannot take priorities yet.'],
      ['The node refused the decision.', 'Only the owner of the team sets a priority.'],
      ['The node refused the decision.', 'A newer decision for this task was already applied.'],
      ['The node refused the decision.', 'The node did not accept it: “No title.”'],
    ])
  })

  it('gives a failed new task the words of the refusals of a task, and not those of a priority', async () => {
    await show({
      kept: [
        failed('a', { kind: 'ticket', status: 404 }),
        failed('b', { kind: 'ticket', status: 403 }),
        failed('c', { kind: 'ticket', status: 400, code: 'newerDecisionApplied', reason: 'Newer.' }),
      ],
    })
    expect(rows().map((row) => detailsOf(row))).toEqual([
      ['The node refused the decision.', 'This team’s board does not take tasks from here.'],
      ['The node refused the decision.', 'Only this team’s owner can make a task here.'],
      ['The node refused the decision.', 'A priority set later for this task was already applied.'],
    ])
  })

  it('is told once: a decision of the log that the outbox holds is not told again, whether the outbox shows it or not', async () => {
    await show({ log: [logged('w'), logged('p'), logged('o')], kept: [kept('w'), kept('p', { kind: 'priority' })] })
    expect(titles()).toEqual(['Kept w', 'Title o'])
  })

  it('shows a waiting answer, and a priority or a new task or a message only once it has failed', async () => {
    await show({
      kept: [kept('a'), kept('b', { kind: 'priority' }), kept('c', { kind: 'ticket' }), failed('d', { kind: 'priority', status: 403 }), failedMessage],
    })
    expect(titles()).toEqual(['Kept a', 'Kept d'])
  })
})

describe('the group of the recent decisions', () => {
  const many = (count: number): DecisionEntry[] => Array.from({ length: count }, (_, index) => logged(`l${index}`))

  it('is not there when there is nothing to show', async () => {
    await show()
    expect(group()).toBeNull()
  })

  it('counts what it holds in its head, the kept ones and the log’s', async () => {
    await show({ log: many(3), kept: [kept('a')] })
    expect(within(group() as HTMLElement).getByRole('button', { name: /Handled/ })).toHaveTextContent('4')
  })

  it('folds the log behind a button after six rows, and gives the rest when it is pressed', async () => {
    await show({ log: many(7) })
    expect(rows()).toHaveLength(6)
    await userEvent.setup().click(within(group() as HTMLElement).getByRole('button', { name: 'Show 1 more' }))
    expect(rows()).toHaveLength(7)
    expect(within(group() as HTMLElement).queryByRole('button', { name: /^Show/ })).toBeNull()
  })

  it('has no button when the log fits in the six rows', async () => {
    await show({ log: many(6) })
    expect(rows()).toHaveLength(6)
    expect(within(group() as HTMLElement).queryByRole('button', { name: /^Show/ })).toBeNull()
  })

  it('counts the kept decisions in the six rows, and always shows one row of the log', async () => {
    await show({ log: many(8), kept: [kept('a'), kept('b')] })
    expect(rows()).toHaveLength(6)
    expect(within(group() as HTMLElement).getByRole('button', { name: 'Show 4 more' })).toBeInTheDocument()
  })

  it('shows one row of the log when the kept decisions fill the six', async () => {
    await show({ log: many(3), kept: ['a', 'b', 'c', 'd', 'e', 'f'].map((id) => kept(id)) })
    expect(rows()).toHaveLength(7)
    expect(within(group() as HTMLElement).getByRole('button', { name: 'Show 2 more' })).toBeInTheDocument()
  })

  it('shows its head only when folded, with no rows and no button, and asks to be unfolded when its head is pressed', async () => {
    const { folds } = await show({ log: many(9), isFolded: true })
    const head = within(group() as HTMLElement).getByRole('button', { name: /Handled/ })
    expect(head).toHaveAttribute('aria-expanded', 'false')
    expect(rows()).toHaveLength(0)
    expect(within(group() as HTMLElement).queryByRole('button', { name: /^Show/ })).toBeNull()
    await userEvent.setup().click(head)
    expect(folds()).toEqual([false])
  })

  const isOpen = (): string | null => within(group() as HTMLElement).getByRole('button', { name: /Handled/ }).getAttribute('aria-expanded')

  it('is folded as given, and asks to be folded when it is open and its head is pressed', async () => {
    await show({ log: many(2), isFolded: undefined })
    expect(isOpen()).toBe('false')
    cleanup()
    const { folds } = await show({ log: many(2) })
    await userEvent.setup().click(within(group() as HTMLElement).getByRole('button', { name: /Handled/ }))
    expect(folds()).toEqual([true])
  })

  it.each([
    ['could not set a priority', failed('f', { kind: 'priority', status: 403 })],
    ['waits to be sent again', kept('w')],
  ])('is open as given while a decision of this browser %s, until the viewer folds it', async (_name, stuck) => {
    await show({ log: many(1), kept: [stuck], isFolded: undefined })
    expect(isOpen()).toBe('true')
    cleanup()
    await show({ log: many(1), kept: [stuck], isFolded: true })
    expect(isOpen()).toBe('false')
  })

  it('is open as given while a decision is being sent and the sign-in is gone, and folded while it is only being sent', async () => {
    const body = { id: 's', account: 'alice', kind: 'answer', payload: {} }
    const sending = kept('s', { phase: 'sending', envelope: { body, signer: 'laptop', signature: 'sig' } as unknown as Signed<Envelope> })
    await show({ kept: [sending], isFolded: undefined, isSignInGone: true })
    // It is still being sent: what opens the group is the sign-in alone.
    expect(loadOutbox().map((entry) => entry.phase)).toEqual(['sending'])
    expect(isOpen()).toBe('true')
    expect(detailsOf(rows()[0] as HTMLElement)).toEqual(['Your sign-in expired. Sign in again and this decision is sent.'])
    cleanup()
    await show({ kept: [sending], isFolded: undefined })
    expect(loadOutbox().map((entry) => entry.phase)).toEqual(['sending'])
    expect(isOpen()).toBe('false')
  })

  it('is open as given while the decision that is open is in it, until the viewer folds it', async () => {
    await show({ log: many(2), isFolded: undefined, selected: decidedKeyOf('l1') })
    expect(isOpen()).toBe('true')
    cleanup()
    await show({ log: many(2), isFolded: undefined, selected: decidedKeyOf('elsewhere') })
    expect(isOpen()).toBe('false')
    cleanup()
    await show({ log: many(2), isFolded: true, selected: decidedKeyOf('l1') })
    expect(isOpen()).toBe('false')
  })

  it('keeps refusal and sign-in warnings in sight if the rows cannot load', async () => {
    const body = { id: 's', account: 'alice', kind: 'answer', payload: {} }
    const sending = kept('s', { phase: 'sending', envelope: { body, signer: 'laptop', signature: 'sig' } as unknown as Signed<Envelope> })
    const rowsHere = vi.spyOn(decisionRows, 'now').mockReturnValue(undefined)
    const load = vi.spyOn(decisionRows, 'load').mockRejectedValue(new Error('Missing file'))
    try {
      await show({ kept: [failed('f', { kind: 'priority', status: 403 }), sending], isFolded: undefined, isSignInGone: true })
      expect(load).toHaveBeenCalledOnce()
      expect(screen.getByText('Could not be sent')).toBeInTheDocument()
      expect(screen.getByText('Your sign-in expired. Sign in again and this decision is sent.')).toBeInTheDocument()
      expect(rows()).toHaveLength(0)
    } finally {
      rowsHere.mockRestore()
      load.mockRestore()
    }
  })

  it('says in its head, while it is folded, that one in it could not be sent', async () => {
    const said = () => within(group() as HTMLElement).queryAllByText('Could not be sent').length
    await show({ log: [logged('r', { state: { kind: 'refused', message: 'Taken.' } })], isFolded: true })
    expect(said()).toBe(1)
    cleanup()
    await show({ kept: [failed('f', { kind: 'priority', status: 403 })], isFolded: true })
    expect(said()).toBe(1)
    cleanup()
    await show({ log: many(2), isFolded: true })
    expect(said()).toBe(0)
  })

  it('says in its head that it is not known if one took effect, unless another could not be sent', async () => {
    const cutShort = logged('c', { state: { kind: 'refused', message: 'The node stopped.', code: 'envelopeCutShort' } })
    const tags = () => Array.from((group() as HTMLElement).querySelectorAll('.decided-tag')).map((tag) => tag.textContent)
    await show({ log: [cutShort], isFolded: true })
    expect(tags()).toEqual(['Not known if it took effect'])
    cleanup()
    await show({ log: [cutShort, logged('r', { state: { kind: 'refused', message: 'Taken.' } })], isFolded: true })
    expect(tags()).toEqual(['Could not be sent'])
  })

  it('is open while words are searched, though it is folded', async () => {
    await show({ log: many(2), isFolded: true, conditions: { query: 'title' } })
    expect(rows()).toHaveLength(2)
  })
})

describe('the decisions the conditions of the inbox leave in', () => {
  const NARROWINGS: ReadonlyArray<readonly [string, Partial<Conditions>]> = [
    ['a kind of request', { kind: 'request' }],
    ['a person who raised requests, whom the log does not say', { froms: [{ org: 'acme', team: 'app', name: 'Bob' }] }],
    ['a place that is another team', { places: ['acme/site'] }],
    ['words that are in no row', { query: 'zebra' }],
  ]

  it.each(NARROWINGS)('leaves out a decision kept and a decision of the log that went through, for %s, and keeps those that did not', async (_name, conditions) => {
    const refused = logged('r', { state: { kind: 'refused', message: 'Taken.' } })
    await show({ log: [logged('a'), refused], kept: [kept('w'), failed('f', { status: 409, reason: 'Taken.' })], conditions })
    expect(titles()).toEqual(['Title r'])
    expect(document.querySelector('.failed-answer-rows summary')).toHaveTextContent('Kept f')
  })

  it.each([
    ['the whole org', ['acme']],
    ['the team', ['acme/app']],
    ['several places', ['acme/site', 'acme/app']],
  ])('keeps the decisions of a team that is in the places: %s', async (_name, places) => {
    await show({ log: [logged('a')], kept: [kept('w')], conditions: { places } })
    expect(titles()).toEqual(['Kept w', 'Title a'])
  })

  it('keeps the decisions of a team that is chosen beside a person of another', async () => {
    await show({ log: [logged('a'), logged('b', { team: 'site' })], kept: [kept('w')], conditions: { places: ['acme/app'], froms: [{ org: 'acme', team: 'site', name: 'Bob' }] } })
    expect(titles()).toEqual(['Kept w', 'Title a'])
  })

  it('leaves out only those of the other team', async () => {
    await show({ log: [logged('a'), logged('b', { team: 'site' })], kept: [kept('w'), kept('x', { team: 'site' })], conditions: { places: ['acme/app'] } })
    expect(titles()).toEqual(['Kept w', 'Title a'])
  })

  it('finds what is kept by its title, its option, its words or its team, whatever the case and the spaces around', async () => {
    await show({
      kept: [kept('a', { itemTitle: 'Menu card' }), kept('b', { chosenLabel: 'Soup' }), kept('c', { text: 'Salt it' }), kept('d', { itemTitle: 'Other' })],
      conditions: { query: '  KITCHEN  ' },
    })
    expect(titles()).toEqual(['Menu card', 'Kept b', 'Kept c', 'Other'])
  })

  it.each([
    ['title', 'menu', ['Menu card']],
    ['option', 'soup', ['Kept b']],
    ['words', 'salt', ['Kept c']],
  ])('finds what is kept by its %s alone', async (_name, query, expected) => {
    await show({ kept: [kept('a', { itemTitle: 'Menu card' }), kept('b', { chosenLabel: 'Soup' }), kept('c', { text: 'Salt it' }), kept('d', { itemTitle: 'Other', org: 'acme', team: 'site' })], conditions: { query } })
    expect(titles()).toEqual(expected)
  })

  it('does not find what is kept across two of its fields', async () => {
    await show({ kept: [kept('a', { itemTitle: 'Alpha', text: 'beta' })], conditions: { query: 'alphabeta' } })
    expect(group()).toBeNull()
  })

  it('does not find what is kept in words it does not hold', async () => {
    await show({ kept: [kept('a', { itemTitle: 'Alpha' })], conditions: { query: 'stryker' } })
    expect(group()).toBeNull()
  })

  it('finds a decision of the log by its title, its label, its words or its team', async () => {
    await show({
      log: [logged('a', { title: 'Menu card' }), logged('b', { choice: 'k', choiceLabel: 'Soup' }), logged('c', { text: 'Salt it' }), logged('d', { team: 'site' })],
      conditions: { query: 'kitchen' },
    })
    expect(titles()).toEqual(['Menu card', 'Title b', 'Title c'])
  })

  it.each([
    ['title', 'menu', ['Menu card']],
    ['label', 'soup', ['Title b']],
    ['words', 'salt', ['Title c']],
  ])('finds a decision of the log by its %s alone', async (_name, query, expected) => {
    await show({ log: [logged('a', { title: 'Menu card' }), logged('b', { choice: 'k', choiceLabel: 'Soup' }), logged('c', { text: 'Salt it' }), logged('d', { team: 'site' })], conditions: { query } })
    expect(titles()).toEqual(expected)
  })

  it('finds a decision of the log by what it was about when it has no title, and by the option’s key when it has no label', async () => {
    await show({ log: [untitled('a', { target: 'r-needle' }), logged('b', { choice: 'needle' })], conditions: { query: 'needle' } })
    expect(titles()).toEqual(['r-needle', 'Title b'])
  })

  it('does not find a decision of the log by what it was about when it has a title, or by the key of an option that has a label', async () => {
    await show({ log: [logged('a', { target: 'r-needle' }), logged('b', { choice: 'needle', choiceLabel: 'Soup' })], conditions: { query: 'needle' } })
    expect(group()).toBeNull()
  })

  it('does not find a decision of the log across its fields', async () => {
    await show({ log: [logged('a', { title: 'Alpha', text: 'beta' })], conditions: { query: 'alphabeta' } })
    expect(group()).toBeNull()
  })

  it('does not find a decision of the log in words it does not hold', async () => {
    await show({ log: [logged('a', { title: 'Alpha' })], conditions: { query: 'stryker' } })
    expect(group()).toBeNull()
  })
})
