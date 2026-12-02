import { render, screen, within } from '@testing-library/react'
import type { OrgChart } from '../../../api/clientApi'
import { I18nProvider } from '../../../i18n'
import type { AgentReading } from '../../useAgentStates'
import { AgentsList } from './AgentsList'

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string): ChartUnit => ({ id, label: id.toUpperCase(), ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const agent = (id: string, in_: string | undefined): OrgChart['members'][number] => ({ id, label: `Agent ${id}`, kind: 'agent', ...(in_ === undefined ? {} : { unit: in_ }), heads: [] })
const person = (id: string, in_: string): OrgChart['members'][number] => ({ id, label: `Pat ${id}`, kind: 'person', unit: in_, heads: [] })
const chart: OrgChart = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [unit('top'), unit('mid', 'top'), unit('other')],
  members: [agent('a', 'mid'), agent('b', 'top'), agent('c', 'mid'), agent('d', 'mid'), agent('x', 'other'), person('p', 'top'), agent('z', undefined)],
}

const reading = (state: AgentReading['state'], extra: Partial<AgentReading> = {}): AgentReading => ({ state, since: undefined, note: '', teamNames: new Map(), ...extra })

function show(readings: Map<string, AgentReading>, props: { isReading?: boolean; unit?: string; locale?: 'en' | 'ja' } = {}) {
  return render(
    <I18nProvider initial={props.locale ?? 'en'}>
      <AgentsList chart={chart} unit={props.unit ?? 'top'} readings={readings} isReading={props.isReading ?? false} />
    </I18nProvider>,
  )
}
const names = (): string[] => [...document.querySelectorAll('.us-name')].map((node) => node.textContent ?? '')
const rowOf = (name: string): HTMLElement => screen.getByText(name).closest('.us-agent') as HTMLElement

describe('the agents of a unit by state', () => {
  it('lists the agents of the unit and the units under it, no person and no agent of another unit or of none, those working first', () => {
    show(new Map([['a', reading('away')], ['b', reading('working')], ['c', reading('idle')], ['d', reading('working')]]))
    expect(names()).toEqual(['Agent b', 'Agent d', 'Agent c', 'Agent a'])
  })

  it('says each state in the words of the talk screen, with since when and the line the team gives', () => {
    show(new Map([['a', reading('working', { since: '2026-11-24T09:05:00Z', note: 'No next item' })]]), { unit: 'mid' })
    const row = rowOf('Agent a')
    expect(within(row).getByText('Working')).toBeInTheDocument()
    expect(row.textContent).toMatch(/since \d/)
    expect(within(row).getByText('No next item')).toBeInTheDocument()
  })

  it('says a state it cannot read, for an agent the teams gave none and for one whose state is unknown, and never idle', () => {
    show(new Map([['c', reading('unknown')]]), { unit: 'mid' })
    expect(within(rowOf('Agent a')).getByText('Its state cannot be read')).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByText('Its state cannot be read')).toBeInTheDocument()
    expect(screen.queryByText('Idle')).not.toBeInTheDocument()
  })

  it('is a placeholder for an agent with no reading while the teams are read, and not for one that has it', () => {
    show(new Map([['a', reading('idle')]]), { unit: 'mid', isReading: true })
    expect(rowOf('Agent c').querySelector('.skeleton')).not.toBeNull()
    expect(screen.queryByText('Its state cannot be read')).not.toBeInTheDocument()
    expect(within(rowOf('Agent a')).getByText('Idle')).toBeInTheDocument()
  })

  it('says no agent gives a state for a unit with none', () => {
    show(new Map(), { unit: 'other', isReading: false })
    expect(names()).toEqual(['Agent x'])
    show(new Map(), { unit: 'nowhere' })
    expect(screen.getByText('No agent gives a state.')).toBeInTheDocument()
  })

  it('says it in Japanese', () => {
    show(new Map([['a', reading('away')]]), { unit: 'mid', locale: 'ja' })
    expect(screen.getByText('エージェント')).toBeInTheDocument()
    expect(within(rowOf('Agent a')).getByText('起動していません')).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByText('状態は読めません')).toBeInTheDocument()
  })
})
