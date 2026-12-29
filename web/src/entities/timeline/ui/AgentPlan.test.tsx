// @vitest-environment jsdom
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import sample from '../../../../../testdata/timelines.sample.json' with { type: 'json' }
import type { AgentTimeline } from '@/api/calls/timelines'
import { readTimelines } from '@/api/timelineAnswers'
import { I18nProvider } from '@/i18n'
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
    expect(screen.queryByText('作業計画はありません')).not.toBeInTheDocument()
  })

  it('says an agent with no step has no plan, and draws no ring', async () => {
    show({ name: 'builder', steps: [], runs: [], requests: [], isUnreadable: false }, 'ja')
    expect(await screen.findByText('作業計画はありません')).toBeInTheDocument()
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
  })
})
