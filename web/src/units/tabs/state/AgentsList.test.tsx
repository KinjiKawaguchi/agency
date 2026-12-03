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

  const minutesAgo = (minutes: number): string => new Date(Date.now() - minutes * 60_000).toISOString()

  it('tells each state by its mark, with the time since in the fewest words and the line the team gives, and no sentence', () => {
    show(new Map([['a', reading('working', { since: minutesAgo(20), note: 'No next item' })], ['c', reading('idle', { since: minutesAgo(180) })], ['d', reading('away', { since: minutesAgo(5) })]]), { unit: 'mid' })
    const working = rowOf('Agent a')
    const mark = within(working).getByRole('img', { name: 'Working' })
    expect(mark).toHaveClass('is-working')
    expect(within(working).getByText(/20 min/)).toBeInTheDocument()
    expect(within(working).getByText('No next item')).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByRole('img', { name: 'Idle' })).toHaveClass('is-idle')
    expect(within(rowOf('Agent c')).getByText(/3 hr/)).toBeInTheDocument()
    // Not running is a dashed ring and no time, and the word is the mark's name only.
    expect(within(rowOf('Agent d')).getByRole('img', { name: 'Not running' })).toHaveClass('is-away')
    expect(rowOf('Agent d').textContent).not.toMatch(/min/)
    // The row says no word of the state: the mark's own name is on the mark, as its title and for a screen reader.
    for (const body of Array.from(document.querySelectorAll('.us-agent-body'))) expect(body.textContent).not.toMatch(/Working|Idle|Not running|since/)
  })

  it('says in the title of the short time what it is: since when, with the date and the time of day, in the language of the screen', () => {
    const since = '2026-12-03T01:41:00.000Z'
    const when = (locale: 'en' | 'ja') => new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(new Date(since))
    const { unmount } = show(new Map([['a', reading('working', { since })], ['c', reading('away', { since })]]), { unit: 'mid' })
    expect(within(rowOf('Agent a')).getByText(/ago|min|hr|day/).closest('.us-time')).toHaveAttribute('title', `since ${when('en')}`)
    expect(rowOf('Agent c').querySelector('.us-time'), 'an agent that is not running has no time and so no title').toBeNull()
    unmount()
    show(new Map([['a', reading('working', { since })]]), { unit: 'mid', locale: 'ja' })
    expect(rowOf('Agent a').querySelector('.us-time')).toHaveAttribute('title', `${when('ja')} から`)
  })

  it('draws the agent of a row that is not running at half strength, and the other agents as they are', () => {
    show(new Map([['a', reading('away')], ['c', reading('working')]]), { unit: 'mid' })
    expect(rowOf('Agent a').querySelector('.participant-mark')).toHaveClass('is-away')
    expect(rowOf('Agent c').querySelector('.participant-mark')).not.toHaveClass('is-away')
  })

  it('puts what the page gives at the end of the row of each agent, by its id', () => {
    render(
      <I18nProvider initial="en">
        <AgentsList chart={chart} unit="mid" readings={new Map()} isReading={false} trailing={(member) => <a href={`#talk-${member}`}>talk {member}</a>} />
      </I18nProvider>,
    )
    expect(within(rowOf('Agent a')).getByRole('link', { name: 'talk a' })).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByRole('link', { name: 'talk c' })).toBeInTheDocument()
  })

  it('says a state it cannot read, for an agent the teams gave none and for one whose state is unknown, and never idle', () => {
    show(new Map([['c', reading('unknown')]]), { unit: 'mid' })
    expect(within(rowOf('Agent a')).getByText('Its state cannot be read')).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByText('Its state cannot be read')).toBeInTheDocument()
    expect(screen.queryByRole('img', { name: 'Idle' })).not.toBeInTheDocument()
    // No mark is drawn for a state that is not known: the agent's own icon, and the words that say so.
    expect(rowOf('Agent c').querySelector('.state-mark')).toBeNull()
  })

  it('is a placeholder for an agent with no reading while the teams are read, and not for one that has it', () => {
    show(new Map([['a', reading('idle')]]), { unit: 'mid', isReading: true })
    expect(rowOf('Agent c').querySelector('.skeleton')).not.toBeNull()
    expect(screen.queryByText('Its state cannot be read')).not.toBeInTheDocument()
    expect(within(rowOf('Agent a')).getByRole('img', { name: 'Idle' })).toBeInTheDocument()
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
    expect(within(rowOf('Agent a')).getByRole('img', { name: '起動していません' })).toBeInTheDocument()
    expect(within(rowOf('Agent c')).getByText('状態は読めません')).toBeInTheDocument()
  })
})
