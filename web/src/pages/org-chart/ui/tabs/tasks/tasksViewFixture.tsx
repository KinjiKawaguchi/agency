import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { fireEvent, render, screen, within } from '@testing-library/react'
import type { ActivityEvent } from '@/api/activityApi'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { createTestNode } from '@/test/testDevice'
import { TabProviders } from './TabProviders'
import { readTickets, type OrgTicketsAnswer, type ShownTicket } from '@/api/ticketsAnswers'
import { TasksView } from './TasksView'

export type ChartUnit = OrgChart['units'][number]
export const unit = (id: string, parent?: string, team = false): ChartUnit => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
export const chartOf = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
export const answer = readTickets(sample)

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The tab's view on a node that answers the team's activity with `events` (or fails to), and takes priorities when `options` says so. */
export function show(chart: OrgChart, unitId: string, given: OrgTicketsAnswer = answer, locale: 'en' | 'ja' = 'en', events: readonly ActivityEvent[] | 'fails' = [], options: Parameters<typeof createTestNode>[0] = {}, node: { aboutIs?: 'never' | 'fails'; isCut?: boolean } = {}) {
  window.localStorage.clear()
  const test = createTestNode({ moreOrgs: false, ...options })
  const client = createApiClient(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/api/about' && node.aboutIs === 'never') return new Promise<Response>(() => undefined)
    if (path === '/api/about' && node.aboutIs === 'fails') return json({ error: 'The node is down.' }, 503)
    if (path.endsWith('/activity')) return events === 'fails' ? json({ error: 'The activity could not be read.' }, 503) : json({ org: 'acme', team: 'app', generatedAt: new Date().toISOString(), truncated: node.isCut === true, events })
    return test.handle(request)
  })
  const view = (answerNow: OrgTicketsAnswer) => (
    <TabProviders client={client} locale={locale}>
      <TasksView chart={chart} unit={unitId} answer={answerNow} />
    </TabProviders>
  )
  const rendered = render(view(given))
  // The tab starts on the tree (TaskTree.test.tsx); the tests here are of the list, the board and the projects.
  const list = within(rendered.container).queryByRole('button', { name: locale === 'ja' ? '一覧' : 'List' })
  if (list !== null) fireEvent.click(list)
  return { node: test, ...rendered, again: (answerNow: OrgTicketsAnswer) => rendered.rerender(view(answerNow)) }
}

export const oneTeam = chartOf(unit('top'), unit('app', 'top', true))
export const rowsOf = (group: HTMLElement) => within(group).getAllByRole('button').filter((button) => button.classList.contains('ut-row'))
export const section = (name: string) => screen.getByRole('region', { name })
export const views = () => screen.getByRole('group', { name: 'View' })
/** The heads of the groups of the list, with how many tasks each has. */
export const headsOf = () => screen.getAllByRole('button').filter((button) => button.classList.contains('ut-group-head')).map((button) => button.textContent)

export const finishedAnswer = (): OrgTicketsAnswer => {
  const team = answer.teams[0]
  const epic = team?.epics[0]
  if (team === undefined || epic === undefined) throw new Error('the sample has an epic')
  const finished = { ...epic, ref: 'app#90', title: 'Finished project', children: [{ ...(epic.children[0] as ShownTicket), ref: 'app#91', status: 'done' as const }] }
  return { ...answer, teams: [{ ...team, epics: [epic, finished] }] }
}

export const board = () => screen.getByRole('group', { name: 'Board of tasks' })
