import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { render, renderHook, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ActivityEvent } from '@/api/activityApi'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { readTickets } from '@/api/ticketsAnswers'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'
import { ApiError } from '@/api/errors'
import { complete, loading, unreadable } from '@/shared/reading'
import { isNotReported, useTeamEvents } from './useTaskEvents'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

// Criteria for #1733, for the activity of a task: what a task's detail says of what happened to it must come from a read that is whole (a `Reading`, src/shared/reading).
// "Nothing has happened" is true only of an answer the node gave whole, and what is cut, failed or not yet answered says so. The tests marked `it.skip` are unmet today
// (the hook returns the query's own result): the migration of this screen turns them on and changes nothing else in them.

const NOW = Date.now()
const ago = (minutes: number): string => new Date(NOW - minutes * 60_000).toISOString()
const EVENTS: ActivityEvent[] = [
  { id: 'e-1', at: ago(50), kind: 'statusChanged', ref: 'app#13', title: 'Ask for a passkey on the sign-in page', from: 'next', to: 'inProgress', epic: 'app#10' },
  { id: 'e-2', at: ago(20), kind: 'prOpened', ref: 'acme/app#41', title: 'feat(web): ask for a passkey', by: 'bob', issue: 'app#13', epic: 'app#10' },
]

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const answerOf = (events: readonly ActivityEvent[], truncated = false) => ({ org: 'acme', team: 'app', generatedAt: new Date().toISOString(), truncated, events })
type Activity = 'pending' | 'fails' | { status: number } | { events: readonly ActivityEvent[]; truncated?: boolean }

/** A node whose activity for the team answers as `activity` says (never, with a failure, or with these events). */
function client(activity: Activity) {
  const node = createTestNode({ moreOrgs: false, tickets: true })
  return createApiClient(async (request) => {
    if (!new URL(request.url).pathname.endsWith('/activity')) return node.handle(request)
    if (activity === 'pending') return new Promise<Response>(() => undefined)
    if (activity === 'fails') return json({ error: 'The activity could not be read.' }, 503)
    if ('status' in activity) return json({ error: 'No such route.' }, activity.status)
    return json(answerOf(activity.events, activity.truncated === true))
  })
}

const unit = (id: string, parent?: string, team = false) => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }

async function openTask(activity: Activity, locale: 'en' | 'ja' = 'en'): Promise<void> {
  const user = userEvent.setup()
  render(
    <TabProviders client={client(activity)} locale={locale}>
      <TasksView chart={chart} unit="top" answer={readTickets(sample)} />
    </TabProviders>,
  )
  await user.click(screen.getByRole('button', { name: locale === 'ja' ? '一覧' : 'List' }))
  const working = screen.getByRole('region', { name: locale === 'ja' ? '作業中のタスク' : 'Tasks that are in progress' })
  await user.click(within(working).getAllByRole('button').find((button) => button.classList.contains('ut-row')) as HTMLElement)
  await screen.findByRole('region', { name: locale === 'ja' ? '動き' : 'Activity' })
}

const NOTHING = 'Nothing has happened in the last 6 hours.'
const FAILED = 'The activity could not be read.'
const NOT_REPORTED = 'This team does not report activity.'
const CUT = 'The last 6 hours hold more than the node gives at once, so the newest may be missing here.'

describe('what a task’s detail says of what happened to it', () => {
  it('says neither that nothing happened nor that the read failed while the node has not answered', async () => {
    await openTask('pending')
    await new Promise((resolve) => setTimeout(resolve, 200))
    const activity = screen.getByRole('region', { name: 'Activity' })
    expect(within(activity).queryByText(NOTHING)).not.toBeInTheDocument()
    expect(within(activity).queryByText(FAILED)).not.toBeInTheDocument()
    expect(within(activity).queryByText(CUT)).not.toBeInTheDocument()
  })

  it('says that nothing happened only for a whole answer with no event for the task', async () => {
    await openTask({ events: [] })
    expect(await screen.findByText(NOTHING)).toBeInTheDocument()
  })

  it('says that the read failed, and not that nothing happened, when it failed', async () => {
    await openTask('fails')
    expect(await screen.findByText(FAILED)).toBeInTheDocument()
    expect(screen.queryByText(NOTHING)).not.toBeInTheDocument()
  })

  it('says that the team does not report activity, as a muted line with no button, when the route answers 404, and neither that the read failed nor that nothing happened', async () => {
    await openTask({ status: 404 })
    const line = await screen.findByText(NOT_REPORTED)
    expect(line).toHaveAttribute('role', 'status')
    expect(line).toHaveClass('muted')
    const activity = within(screen.getByRole('region', { name: 'Activity' }))
    expect(activity.queryByRole('button')).not.toBeInTheDocument()
    expect(activity.queryByText(FAILED)).not.toBeInTheDocument()
    expect(activity.queryByText(NOTHING)).not.toBeInTheDocument()
  })

  it.each([403, 500, 502, 503])('says that the read failed, and not that the team does not report activity, for a %i', async (status) => {
    await openTask({ status })
    expect(await screen.findByText(FAILED)).toBeInTheDocument()
    expect(screen.queryByText(NOT_REPORTED)).not.toBeInTheDocument()
  })

  it('says it in Japanese: the team does not report activity, and the read failed', async () => {
    await openTask({ status: 404 }, 'ja')
    expect(await screen.findByText('このチームは、動きを知らせません。')).toBeInTheDocument()
    expect(screen.queryByText('動きを読み込めませんでした。')).not.toBeInTheDocument()
  })

  it('says in Japanese that the read failed for a failure that is not a 404', async () => {
    await openTask('fails', 'ja')
    expect(await screen.findByText('動きを読み込めませんでした。')).toBeInTheDocument()
    expect(screen.queryByText('このチームは、動きを知らせません。')).not.toBeInTheDocument()
  })

  it('says that the answer is cut, and not that nothing happened, when the node cut it', async () => {
    await openTask({ events: [], truncated: true })
    expect(await screen.findByText(CUT)).toBeInTheDocument()
    expect(screen.queryByText(NOTHING)).not.toBeInTheDocument()
  })

  it('lists what happened and says the answer is cut beside it', async () => {
    await openTask({ events: EVENTS, truncated: true })
    const activity = within(await screen.findByRole('region', { name: 'Activity' }))
    expect(await activity.findAllByRole('listitem')).toHaveLength(2)
    expect(activity.getByText(CUT)).toBeInTheDocument()
  })
})

describe('which failed read says that the team does not report activity', () => {
  const notFound = { why: 'No such route.', cause: new ApiError('No such route.', 404) }
  const unavailable = { why: 'Unavailable.', cause: new ApiError('Unavailable.', 503) }

  it('is a read that failed with a 404, among others too', () => {
    expect(isNotReported(unreadable([notFound]))).toBe(true)
    expect(isNotReported(unreadable([unavailable, notFound]))).toBe(true)
  })

  it('is not a read that failed in any other way, or whose cause is not the node’s answer', () => {
    expect(isNotReported(unreadable([unavailable]))).toBe(false)
    expect(isNotReported(unreadable([{ why: 'Failed to fetch', cause: new TypeError('Failed to fetch') }]))).toBe(false)
    expect(isNotReported(unreadable([{ why: 'Not found.' }]))).toBe(false)
  })

  it('is not a read that is loading or whole', () => {
    expect(isNotReported(loading())).toBe(false)
    expect(isNotReported(complete([]))).toBe(false)
  })
})

describe('the read of a team’s activity', () => {
  const wrapper = (activity: Activity) =>
    function Wrapper({ children }: { children: React.ReactNode }) {
      return <TabProviders client={client(activity)}>{children}</TabProviders>
    }

  it('is loading until the node answers (#1733)', () => {
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper: wrapper('pending') })
    expect(result.current).toStrictEqual({ status: 'loading' })
  })

  it('is complete with the events when the node gave the answer whole (#1733)', async () => {
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper: wrapper({ events: EVENTS }) })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'complete', value: EVENTS }))
  })

  it('is complete and empty when the node gave a whole answer with no event: that is the one case of "nothing" (#1733)', async () => {
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper: wrapper({ events: [] }) })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'complete', value: [] }))
  })

  it('is partial when the node cut the answer: what it gave is read so far, and the newest events are named as missing (#1733)', async () => {
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper: wrapper({ events: EVENTS, truncated: true }) })
    await waitFor(() => expect(result.current.status).toBe('partial'))
    expect(result.current).toMatchObject({ readSoFar: EVENTS, missing: [{ state: 'partial' }] })
  })

  it('is unreadable when the read fails, with the node’s words (#1733)', async () => {
    const { result } = renderHook(() => useTeamEvents('acme', 'app'), { wrapper: wrapper('fails') })
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
    expect(result.current).toMatchObject({ failures: [{ why: 'The activity could not be read.' }] })
  })
})
