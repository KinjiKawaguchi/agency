import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { AgentTimeline, Step, StepState } from '@/api/calls/timelines'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const at = (time: string): string => `2026-11-24T${time}:00Z`

const step = (id: string, state: StepState, over: Partial<Step> = {}): Step => ({ id, title: `Step ${id}`, state, isWithheld: false, changedAt: at('11:00'), isUnchanged: false, spans: [], steps: [], ...over })
const done = (id: string): Step => step(id, 'done', { spans: [{ state: 'doing', from: at('10:00'), to: at('10:05') }] })
const agentWith = (steps: readonly Step[], over: Partial<AgentTimeline> = {}): AgentTimeline => ({ name: 'lead', steps: [...steps], runs: [], requests: [], isUnreadable: false, ...over })
const answerOf = (agents: readonly AgentTimeline[]): Response => json({ org: 'acme', team: 'app', generatedAt: at('12:00'), since: at('00:00'), agents })

interface Shown {
  /** What the node answers for the app team's timelines. */
  timelines: () => Response
  path?: string
  locale?: 'en' | 'ja'
  parties?: readonly object[]
}

/** The page of the app team's lead on a mock node, with the reads of timelines counted. */
function show({ timelines, path = '/org/acme/app?person=app-lead', locale = 'en', parties = [{ name: 'lead', id: 'app-lead' }] }: Shown) {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url, 'http://mock.local')
    if (pathname.endsWith('/timelines')) {
      asked.push(pathname)
      return timelines()
    }
    const answer = await node.handle(request)
    if (pathname !== '/api/orgs/acme/teams/app/view') return answer
    return json({ ...(await answer.json()), agentParties: parties }, answer.status)
  })
  renderApp({ path, locale, node, client, enrolled: true })
  return asked
}

/** The part once it says `text`: what stands in while its code loads is a region of the same name, so the region is taken only then. */
async function partSaying(text: string, name = 'Timeline'): Promise<HTMLElement> {
  await screen.findByText(text, {}, { timeout: 5000 })
  return screen.getByRole('region', { name })
}

describe('the timeline on an agent’s page', () => {
  it('uses the step’s request id in its own team and replaces the open request beside the plan', async () => {
    const requests = [{ id: 'r-20261124-110000-a1b2', step: 'a' }, { id: 'r-20261124-113000-c3d4', step: 'a' }]
    show({ timelines: () => answerOf([agentWith([step('a', 'waiting')], { requests })]) })
    const timeline = within(await partSaying('Step a'))
    const user = userEvent.setup()
    const question = await timeline.findByRole('link', { name: /Which database/ })
    expect(decodeURIComponent(question.getAttribute('href') ?? '')).toBe('/org/acme/app?person=app-lead&request=acme:app:r-20261124-110000-a1b2')
    await user.click(question)
    await screen.findByRole('complementary', { name: /Which database/ })
    await user.click(timeline.getByRole('link', { name: /Add a second frontend/ }))
    await screen.findByRole('complementary', { name: /Add a second frontend/ })
    expect(document.querySelectorAll('.request-side')).toHaveLength(1)
    await user.click(screen.getByRole('button', { name: 'Close the request' }))
    await waitFor(() => expect(document.querySelector('.request-side')).toBeNull())
    expect(question).toBeVisible()
  })

  it('stands first, with the steps done long ago under one row and how many are done beside its name', async () => {
    show({ timelines: () => answerOf([agentWith([done('a'), done('b'), done('c'), done('d'), step('e', 'doing', { spans: [{ state: 'doing', from: at('11:20') }] }), step('f', 'todo')])]) })
    const timeline = await partSaying('Step e')
    expect(within(timeline).getByText('3 done')).toBeInTheDocument()
    expect(within(timeline).getByRole('img', { name: '4 of 6 done' })).toBeInTheDocument()
    expect(within(timeline).getByText('40 min')).toBeInTheDocument()
    expect(screen.getAllByRole('heading', { level: 3 })[0]).toHaveTextContent('Timeline')
  })

  it('says an agent with no plan has no steps', async () => {
    show({ timelines: () => answerOf([agentWith([])]), locale: 'ja' })
    const timeline = await partSaying('手順はありません', 'タイムライン')
    expect(within(timeline).queryByRole('img')).not.toBeInTheDocument()
  })

  it('lists the background run under way, and folds those that are over', async () => {
    const runs = [{ id: 'r1', text: 'types', from: at('10:00'), to: at('10:05') }, { id: 'r2', text: 'tests', from: at('11:50') }]
    show({ timelines: () => answerOf([agentWith([], { runs })]) })
    const timeline = within(await partSaying('tests'))
    expect(timeline.getByRole('button', { name: /^In progress\s*tests\s*10 min$/ })).toBeInTheDocument()
    expect(timeline.getByRole('button', { name: /1 ended background run$/ })).toHaveAttribute('aria-expanded', 'false')
  })

  it('shows a step the node calls unchanged as stalled, and for how long', async () => {
    show({ timelines: () => answerOf([agentWith([step('a', 'doing', { isUnchanged: true, changedAt: at('11:15'), spans: [{ state: 'doing', from: at('11:00') }] })])]) })
    const timeline = await partSaying('Step a')
    expect(within(timeline).getByRole('img', { name: 'Unchanged' })).toBeInTheDocument()
    expect(within(timeline).getByText('No change for 45 min')).toBeInTheDocument()
  })

  it('says a record cannot be read, and not that there is no plan', async () => {
    show({ timelines: () => answerOf([agentWith([], { isUnreadable: true })]) })
    const timeline = await partSaying('Its record cannot be read')
    expect(within(timeline).queryByText('No steps')).not.toBeInTheDocument()
  })

  it('shows a read that failed, and reads again when asked', async () => {
    let isDown = true
    show({ timelines: () => (isDown ? json({ error: 'the view is not ready' }, 503) : answerOf([agentWith([step('a', 'todo')])])) })
    const retry = await screen.findByRole('button', { name: 'Try again' }, { timeout: 5000 })
    const timeline = screen.getByRole('region', { name: 'Timeline' })
    expect(timeline).toContainElement(retry)
    expect(within(timeline).queryByText('No steps')).not.toBeInTheDocument()
    isDown = false
    await userEvent.click(retry)
    expect(await within(timeline).findByText('Step a')).toBeInTheDocument()
    expect(within(timeline).queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is not there for a viewer the node refuses', async () => {
    const asked = show({ timelines: () => json({ error: 'not for you' }, 403) })
    await waitFor(() => expect(asked).not.toHaveLength(0))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Timeline' })).not.toBeInTheDocument())
    expect(screen.getByRole('heading', { level: 2, name: /App lead/ })).toBeInTheDocument()
  })

  it('is not there for an agent no team names, and no timeline is read', async () => {
    const asked = show({ timelines: () => answerOf([]), parties: [] })
    await screen.findByRole('region', { name: 'Where they are' })
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Timeline' })).not.toBeInTheDocument())
    expect(asked).toEqual([])
  })

  it('is neither shown nor read on a person’s page', async () => {
    const asked = show({ timelines: () => answerOf([]), path: '/org/acme/product?person=alice' })
    await screen.findByRole('region', { name: 'Where they are' })
    expect(screen.queryByRole('region', { name: 'Timeline' })).not.toBeInTheDocument()
    expect(asked).toEqual([])
  })
})
