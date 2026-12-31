// @vitest-environment jsdom
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/timelines.sample.json' with { type: 'json' }
import type { AgentTimeline, BackgroundRun } from '@/api/calls/timelines'
import { readTimelines } from '@/api/timelineAnswers'
import { I18nProvider } from '@/i18n'
import { useState } from 'react'
import { AgentPlan } from './AgentPlan'

const answer = readTimelines(sample)
const builder = answer.agents[0] as AgentTimeline

function show(agent: AgentTimeline, locale: 'en' | 'ja' = 'en') {
  const component = () => <AgentPlan agent={agent} generatedAt={answer.generatedAt} team={{ org: 'acme', team: 'app' }} />
  const router = createRouter({ routeTree: createRootRoute({ component }), history: createMemoryHistory({ initialEntries: ['/'] }) })
  render(
    <I18nProvider initial={locale}>
      <RouterProvider router={router} />
    </I18nProvider>,
  )
}

const time = (minute: number): string => new Date(Date.parse(answer.generatedAt) - minute * 60_000).toISOString()
/** A run that began `begun` minutes before the answer and, once over, ended `ended` minutes before it. */
const run = (id: string, begun: number, ended?: number, over: Partial<BackgroundRun> = {}): BackgroundRun => ({ id, text: id, from: time(begun), ...(ended === undefined ? {} : { to: time(ended) }), ...over })
const running = (runs: BackgroundRun[], over: Partial<AgentTimeline> = {}): AgentTimeline => ({ name: 'builder', steps: [], runs, requests: [], isUnreadable: false, ...over })
const inOrder = (first: Element, second: Element): boolean => (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0
/** A row by all it says, its mark first. The spaces between its parts come from the styles, which are not here. */
const saying = (words: string) => (name: string) => name.replace(/\s/g, '') === words.replace(/\s/g, '')
/** The rows that a row holds: what the mark of each says, its title, and its time. */
const rowsIn = (row: HTMLElement): string[] =>
  within(within(row.closest('li') as HTMLElement).getByRole('list'))
    .getAllByRole('button')
    .map((line) => [within(line).getByRole('img').getAttribute('aria-label'), line.querySelector('.tl-title')?.textContent, line.querySelector('.tl-took')?.textContent].join(' '))

/** The plan, with a way to give it the node's next answer. */
function showLive(first: AgentTimeline): (next: AgentTimeline) => void {
  let give: (next: AgentTimeline) => void = () => undefined
  const component = () => {
    const [agent, setAgent] = useState(first)
    give = setAgent
    return <AgentPlan agent={agent} generatedAt={answer.generatedAt} team={{ org: 'acme', team: 'app' }} />
  }
  const router = createRouter({ routeTree: createRootRoute({ component }), history: createMemoryHistory({ initialEntries: ['/'] }) })
  render(
    <I18nProvider initial="en">
      <RouterProvider router={router} />
    </I18nProvider>,
  )
  return (next) => act(() => give(next))
}

describe('the background runs of no step', () => {
  it('stand under one closed row with their number once they are over, and nothing says that there are no steps', async () => {
    show(running([run('old', 60, 50), run('new', 30, 20)]))
    const row = await screen.findByRole('button', { name: saying('Ended 2 ended background runs') })
    expect(row).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText('No steps')).not.toBeInTheDocument()
    // What a closed row holds is not to be read: `data-open` is what the styles hide it by.
    expect(row.closest('li')).toHaveAttribute('data-open', 'false')
  })

  it('are listed the newest first once the row is opened with the keyboard, in the shape of a step', async () => {
    show(running([run('old', 60, 50), run('withheld', 45, 40, { text: undefined }), run('new', 30, 20)]))
    const row = await screen.findByRole('button', { name: saying('Ended 3 ended background runs') })
    row.focus()
    await userEvent.keyboard('{Enter}')
    expect(row).toHaveAttribute('aria-expanded', 'true')
    expect(row.closest('li')).toHaveAttribute('data-open', 'true')
    expect(rowsIn(row)).toEqual(['Ended new 10 min', 'Ended Background run 5 min', 'Ended old 10 min'])
    await userEvent.keyboard(' ')
    expect(row).toHaveAttribute('aria-expanded', 'false')
  })

  it('are rows by themselves while they are under way, the newest first, over the row of those that are over', async () => {
    show(running([run('first', 90), run('over', 60, 50), run('second', 10)]))
    const row = await screen.findByRole('button', { name: saying('Ended 1 ended background run') })
    const [second, first] = [screen.getByRole('button', { name: saying('In progress second 10 min') }), screen.getByRole('button', { name: saying('In progress first 1 h 30 min') })]
    expect([inOrder(second, first), inOrder(first, row)]).toEqual([true, true])
    expect(screen.queryByText('No steps')).not.toBeInTheDocument()
    expect(rowsIn(row)).toEqual(['Ended over 10 min'])
  })

  it('say when they ran once their row is opened, as a step does', async () => {
    show(running([run('on', 45)]))
    const row = await screen.findByRole('button', { name: saying('In progress on 45 min') })
    expect(screen.queryByText(/^from /)).not.toBeInTheDocument()
    expect(screen.queryByText('No steps')).not.toBeInTheDocument()
    await userEvent.click(row)
    expect(screen.getByText(/^from /)).toBeInTheDocument()
  })

  it('are one row with how often they ran when they have the same title, and each has its times there', async () => {
    show(running([run('r1', 60, 50, { text: 'tests' }), run('r2', 40, 38, { text: 'tests' }), run('r3', 20, 19, { text: 'tests' })]), 'ja')
    const row = await screen.findByRole('button', { name: saying('終了 終了したバックグラウンド処理3件') })
    expect(rowsIn(row)).toEqual(['終了 tests 3回 1分'])
    await userEvent.click(screen.getByText('tests'))
    expect(screen.getAllByText(/〜/)).toHaveLength(3)
  })

  it('count every run of many and not the rows, and are never called done, whatever is told of how a run ended', async () => {
    show(running(Array.from({ length: 40 }, (_, index) => run(`r${index}`, 500 - index * 10, 495 - index * 10, { text: index < 30 ? `r${index}` : 'again', ...(index % 2 === 0 ? { outcome: 'succeeded' as const } : {}) }))))
    const row = await screen.findByRole('button', { name: saying('Ended 40 ended background runs') })
    expect(rowsIn(row)).toHaveLength(31)
    expect(screen.queryByRole('img', { name: 'Done' })).not.toBeInTheDocument()
    expect(document.querySelector('[data-kind="done"]')).toBeNull()
  })

  it.each([
    ['en', 'Ended 5 ended background runs (2 failed)', ['Stopped review 3 min', 'Failed tests 2 times 2 min', 'Ended build 5 min', 'Ended old 10 min'], 'Failed'],
    ['ja', '終了 終了したバックグラウンド処理5件（失敗2件）', ['停止 review 3分', '失敗 tests 2回 2分', '終了 build 5分', '終了 old 10分'], '失敗'],
  ] as const)('say which failed and which were stopped, and how many failed while they are folded, in %s', async (locale, folded, rows, word) => {
    const runs = [
      run('old', 90, 80),
      run('build', 60, 55, { outcome: 'succeeded' }),
      run('r1', 50, 45, { text: 'tests', outcome: 'failed' }),
      run('r2', 40, 38, { text: 'tests', outcome: 'failed' }),
      run('review', 30, 27, { outcome: 'stopped' }),
    ]
    show(running(runs), locale)
    const row = await screen.findByRole('button', { name: saying(folded) })
    expect(rowsIn(row)).toEqual(rows)
    // The word stands in the row as well as in the mark's name, so that no one has to know the mark; it is read once.
    const failed = screen.getByText('tests').closest('li') as HTMLElement
    expect(failed).toHaveAttribute('data-kind', 'failed')
    expect(within(failed).getByText(word)).toHaveAttribute('aria-hidden', 'true')
    expect(document.querySelectorAll('.tl-outcome')).toHaveLength(2)
  })

  it('have a mark of their own for each way they stand', async () => {
    show(running([run('on', 95), run('old', 90, 80), run('bad', 60, 55, { outcome: 'failed' }), run('cut', 30, 27, { outcome: 'stopped' })]))
    const row = await screen.findByRole('button', { name: saying('Ended 3 ended background runs (1 failed)') })
    const marks = within(row.closest('.tl') as HTMLElement).getAllByRole('img')
    expect(marks.map((mark) => mark.getAttribute('aria-label'))).toEqual(['In progress', 'Ended', 'Stopped', 'Failed', 'Ended'])
    expect(new Set(marks.map((mark) => mark.innerHTML)).size).toBe(4)
  })

  it('say on their step that they failed or were stopped', async () => {
    const steps = [{ id: 'a', title: 'Step a', state: 'doing' as const, isWithheld: false, changedAt: time(60), isUnchanged: false, spans: [{ state: 'doing' as const, from: time(60) }], steps: [] }]
    const of = (id: string, outcome: BackgroundRun['outcome'], over: Partial<BackgroundRun> = {}) => run(id, 60, 50, { step: 'a', outcome, ...over })
    show(running([of('bad', 'failed'), of('cut', 'stopped'), of('well', 'succeeded'), of('none', 'failed', { text: undefined })], { steps }))
    const step = (await screen.findByText('Step a')).closest('li') as HTMLElement
    const failed = within(step).getByText('Failed in the background: bad, 10 min')
    expect(failed).toHaveClass('tl-outcome-failed')
    expect(within(step).getByText('Stopped in the background: cut, 10 min')).not.toHaveClass('tl-outcome-failed')
    expect(within(step).getByText('Ran in the background: well, 10 min')).not.toHaveClass('tl-outcome-failed')
    expect(within(step).getByText('Failed in the background, 10 min')).toBeInTheDocument()
  })

  it('stay under their step when they belong to one, and then there is no row', async () => {
    const steps = [{ id: 'a', title: 'Step a', state: 'doing' as const, isWithheld: false, changedAt: time(60), isUnchanged: false, spans: [{ state: 'doing' as const, from: time(60) }], steps: [] }]
    show(running([run('over', 60, 50, { step: 'a' }), run('on', 10, undefined, { step: 'a' })], { steps }))
    const step = (await screen.findByText('Step a')).closest('li') as HTMLElement
    expect(within(step).getByText('Ran in the background: over, 10 min')).toBeInTheDocument()
    expect(within(step).getByText('Running in the background: on, 10 min')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /ended background/ })).not.toBeInTheDocument()
  })

  it('keep the row open, and the same button, when the next answer has one more that is over', async () => {
    const give = showLive(running([run('old', 60, 50), run('on', 30)]))
    const row = await screen.findByRole('button', { name: saying('Ended 1 ended background run') })
    await userEvent.click(row)
    give(running([run('old', 60, 50), run('on', 30, 0)]))
    expect(screen.getByRole('button', { name: saying('Ended 2 ended background runs') })).toBe(row)
    expect(row).toHaveAttribute('aria-expanded', 'true')
    expect(row).toHaveFocus()
    expect(rowsIn(row)).toEqual(['Ended on 30 min', 'Ended old 10 min'])
    expect(screen.queryByRole('img', { name: 'In progress' })).not.toBeInTheDocument()
  })

  it('keep a row of the same title open when a newer run joins it', async () => {
    const tests = (id: string, begun: number, ended: number) => run(id, begun, ended, { text: 'tests' })
    const give = showLive(running([tests('r1', 60, 50)]))
    await userEvent.click(await screen.findByRole('button', { name: saying('Ended 1 ended background run') }))
    const row = screen.getByRole('button', { name: saying('Ended tests 10 min') })
    await userEvent.click(row)
    give(running([tests('r1', 60, 50), tests('r2', 40, 38)]))
    expect(row).toHaveAttribute('aria-expanded', 'true')
    expect(row).toHaveTextContent('tests 2 times')
  })
})

describe('an agent’s plan', () => {
  it('draws each step with its state, and the steps it is made of', async () => {
    show(builder)
    expect(await screen.findByText('Skip repeated events')).toBeInTheDocument()
    expect(screen.getByText('Record received ids')).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Dropped' })).toBeInTheDocument()
  })

  it('draws a mark of its own for each state a step can be in', async () => {
    const states = ['todo', 'doing', 'waiting', 'blocked', 'paused', 'done'] as const
    const steps = states.map((state) => ({ id: state, title: state, state, isWithheld: false, changedAt: answer.generatedAt, isUnchanged: false, spans: [], steps: [] }))
    show({ name: 'builder', steps, runs: [], requests: [], isUnreadable: false })
    await screen.findByText('todo')
    const marks = screen.getAllByRole('img').map((mark) => mark.innerHTML)
    expect(new Set(marks).size).toBe(states.length)
  })

  it('says a withheld title is not shown, and never leaves the row empty', async () => {
    show(builder, 'ja')
    expect(await screen.findByText('内容は表示しません')).toBeInTheDocument()
  })

  it('goes from a step to the request raised while it was under way', async () => {
    show(builder)
    const link = await screen.findByRole('link', { name: 'Open the request' })
    expect(decodeURIComponent(link.getAttribute('href') ?? '')).toBe('/desk?item=acme:app:r-20261124-111400-a1b2')
  })

  it('shows what a done step found and its times once the row is opened', async () => {
    show(builder)
    const row = await screen.findByRole('button', { name: /Read the receiver/ })
    expect(screen.queryByText('Ids were not kept')).not.toBeInTheDocument()
    await userEvent.click(row)
    expect(row).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByText('Ids were not kept')).toBeInTheDocument()
  })

  it('says the record cannot be read, and not that there is no plan', async () => {
    show({ name: 'builder', steps: [], runs: [], requests: [], isUnreadable: true }, 'ja')
    expect(await screen.findByText('記録を読めません')).toBeInTheDocument()
    expect(screen.queryByText('手順はありません')).not.toBeInTheDocument()
  })

  it('says of an agent with no step and no background run that there are no steps, and draws no ring', async () => {
    show({ name: 'builder', steps: [], runs: [], requests: [], isUnreadable: false }, 'ja')
    expect(await screen.findByText('手順はありません')).toBeInTheDocument()
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
  })
})
