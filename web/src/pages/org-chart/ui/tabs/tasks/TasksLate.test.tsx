import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { readTickets } from '@/api/ticketsAnswers'
import type { OnDemand } from '@/shared/lib/loading'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { TasksView } from './TasksView'

// How often files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('@/shared/lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

// The files of the parts that the list does not wait for come, or do not, when the test says so.
const held = vi.hoisted(() => ({ sources: new Map<string, unknown>(), loads: [] as Array<{ name: string; arrive: () => void; fail: () => void }>, served: (): Promise<string> => Promise.resolve('same') }))
vi.mock('./parts', () => {
  const source = (name: string) => held.sources.get(name) as OnDemand<unknown>
  const part = (name: string) => ({ now: () => source(name).now(), load: () => source(name).load() })
  return { tools: part('tools'), taskDetail: part('taskDetail'), projectDetail: part('projectDetail'), taskBoard: part('taskBoard'), projectsProgress: part('projectsProgress') }
})
vi.mock('@/shared/lib/loading/servedBuild', () => ({ servedBuild: () => held.served() }))

const modules: Record<string, unknown> = {}
beforeAll(async () => {
  modules.tools = await import('./TasksTools')
  modules.taskDetail = await import('./TaskDetail')
})

beforeEach(async () => {
  const { onDemand } = await import('@/shared/lib/loading')
  held.loads = []
  held.served = () => Promise.resolve('same')
  for (const name of ['tools', 'taskDetail', 'projectDetail', 'taskBoard', 'projectsProgress']) {
    held.sources.set(name, onDemand(() => new Promise((resolve, reject) => held.loads.push({ name, arrive: () => resolve(modules[name]), fail: () => reject(new TypeError('not loaded')) }))))
  }
})

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('top'), unit('app', 'top', true)], members: [] }
const TASK = /Ask for a passkey on the sign-in page/

function show(assignee?: string) {
  window.localStorage.clear()
  const test = createTestNode({ moreOrgs: false, tickets: true, createTicket: true })
  const client = createApiClient((request) => test.handle(request))
  return render(
    <TabProviders client={client} locale="en">
      <TasksView chart={chart} unit="top" answer={readTickets(sample)} {...(assignee === undefined ? {} : { assignee, onAssignee: () => undefined })} />
    </TabProviders>,
  )
}

/** The load of the part `name` that was asked for last, once it is. */
async function asked(name: string) {
  await waitFor(() => expect(held.loads.some((one) => one.name === name)).toBe(true))
  return held.loads.filter((one) => one.name === name).at(-1) as (typeof held.loads)[number]
}

describe('the parts of the tasks tab that its list does not wait for', () => {
  it('come after the list, into the place their shape holds', async () => {
    show()
    expect(screen.getByRole('button', { name: TASK })).toBeInTheDocument()
    // The words stand, and are not yet controls.
    expect(screen.getByText('Board')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Board' })).not.toBeInTheDocument()
    const load = await asked('tools')
    await act(async () => load.arrive())
    expect(await screen.findByRole('button', { name: 'Board' })).toBeInTheDocument()
  })

  it('say that they did not come, and are asked for again at a press', async () => {
    show()
    const first = await asked('tools')
    await act(async () => first.fail())
    expect(await screen.findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    fireEvent.click(screen.getByRole('button', { name: 'Load again' }))
    await waitFor(() => expect(held.loads.filter((one) => one.name === 'tools')).toHaveLength(2))
    const second = await asked('tools')
    await act(async () => second.arrive())
    expect(await screen.findByRole('button', { name: 'Board' })).toBeInTheDocument()
  })

  it('leave written who the address narrows the list to, where the filters did not come', async () => {
    const { container } = show('none')
    const load = await asked('tools')
    await act(async () => load.fail())
    await screen.findByRole('button', { name: 'Load again' })
    expect([...container.querySelectorAll('.ut-achip')].map((chip) => chip.textContent)).toEqual(['No assignee'])
  })

  it('leave one button that asks for a task, from the moment they did not come', async () => {
    // The node has not yet said what it serves: the shape still stands where the parts did not come.
    held.served = () => new Promise(() => undefined)
    show()
    await screen.findByRole('button', { name: 'Add a task' })
    const load = await asked('tools')
    await act(async () => load.fail())
    expect(screen.queryByRole('button', { name: 'Load again' })).not.toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Add a task' })).toHaveLength(1)
  })

  it('keep the way back over a task whose detail has not come, or did not', async () => {
    const { container } = show()
    fireEvent.click(screen.getByRole('button', { name: TASK }))
    const load = await asked('taskDetail')
    expect(container.querySelector('.ut-close')).not.toBeNull()
    await act(async () => load.fail())
    expect(await screen.findByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(screen.getByRole('button', { name: 'Load again' })).toBeInTheDocument()
    fireEvent.click(container.querySelector('.ut-close') as HTMLElement)
    expect(screen.queryByRole('button', { name: 'Load again' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: TASK })).toBeVisible()
  })
})
