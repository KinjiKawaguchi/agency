import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, within } from '@testing-library/react'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import type { PersonStatus } from '../../../api/teamview'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import { createMockNode } from '../../../mock/node'
import { ParticipantLanes } from './ParticipantLanes'
import type { ParticipantRow, UnitParticipants } from './participants'
import { LANES } from './participants'
import type { Presence } from '../../../people/state'

const minutesAgo = (minutes: number): string => new Date(Date.now() - minutes * 60_000).toISOString()
const person = (change: Partial<PersonStatus>): PersonStatus => ({ id: 'a', label: 'Ann', kind: 'agent', role: 'member', state: 'working', status: '', holding: [], ...change })
const row = (presence: Presence, change: Partial<PersonStatus>, team = 'app'): ParticipantRow => ({ org: 'acme', team, label: team.toUpperCase(), person: person(change), presence })
const lanesOf = (rows: readonly ParticipantRow[], isComplete = true): UnitParticipants => ({
  teams: [],
  lanes: LANES.map((presence) => ({ presence, rows: rows.filter((one) => one.presence === presence) })).filter((lane) => lane.rows.length > 0),
  blocked: [],
  isComplete,
})

function show(participants: UnitParticipants, props: { isTeamShown?: boolean; locale?: 'en' | 'ja' } = {}) {
  return render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={createApiClient(createMockNode().handle)}>
        <I18nProvider initial={props.locale ?? 'en'}>
          <ParticipantLanes participants={participants} isTeamShown={props.isTeamShown ?? false} />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}
const rowOf = (name: string): HTMLElement => screen.getByText(name).closest('.us-agent') as HTMLElement

describe('the participants of a unit, in lanes', () => {
  it('draws a lane for each state that has somebody, titled by the state, in the order of the page', () => {
    show(lanesOf([row('away', { id: 'z', label: 'Zed' }), row('needs-you', { id: 'n', label: 'Nan', kind: 'human' }), row('working', { id: 'w', label: 'Wes' })]))
    expect([...document.querySelectorAll('.us-lane-h')].map((head) => head.textContent)).toEqual(['Needs your answer', 'Working', 'Away'])
  })

  it('tells each participant by the mark of the state their team gives, and a person by the person’s icon', () => {
    show(lanesOf([row('working', { id: 'w', label: 'Wes', state: 'working' }), row('needs-you', { id: 'n', label: 'Nan', kind: 'human', state: 'idle' })]))
    expect(within(rowOf('Wes')).getByRole('img', { name: 'Working' })).toHaveClass('is-working')
    expect(rowOf('Wes').querySelector('use[href="#i-agent"]')).not.toBeNull()
    // The lane is about the viewer's turn; the mark is the participant's own state.
    expect(within(rowOf('Nan')).getByRole('img', { name: 'Idle' })).toHaveClass('is-idle')
    expect(rowOf('Nan').querySelector('use[href="#i-person"]')).not.toBeNull()
  })

  it('shows the time since in the fewest words, with the date in its title, the line the team gives, and none for one not running', () => {
    const since = minutesAgo(20)
    show(lanesOf([row('working', { id: 'w', label: 'Wes', since, status: 'No next item' }), row('away', { id: 'z', label: 'Zed', state: 'away', since })]))
    expect(within(rowOf('Wes')).getByText(/20 min/).closest('.us-time')).toHaveAttribute('title', expect.stringMatching(/^since /))
    expect(within(rowOf('Wes')).getByText('No next item')).toBeInTheDocument()
    expect(rowOf('Zed').querySelector('.us-time')).toBeNull()
    expect(rowOf('Zed').querySelector('.participant-mark')).toHaveClass('is-away')
  })

  it('says no time for a participant whose team gives none, and no line for one that gives no line', () => {
    show(lanesOf([row('working', { id: 'w', label: 'Wes', state: 'working', status: '' })]))
    expect(rowOf('Wes').querySelector('.us-time')).toBeNull()
    expect(rowOf('Wes').querySelector('.us-note-line')).toBeNull()
  })

  it('draws no mark for a state the team does not know, and no time', () => {
    show(lanesOf([row('idle', { id: 'u', label: 'Una', state: 'unknown', since: minutesAgo(5) })]))
    expect(rowOf('Una').querySelector('.state-mark')).toBeNull()
    expect(rowOf('Una').querySelector('.us-time')).toBeNull()
  })

  it('names the team on a row only when the unit has several', () => {
    const rows = [row('working', { id: 'a', label: 'Ann' }, 'app')]
    const { unmount } = show(lanesOf(rows), { isTeamShown: true })
    expect(within(rowOf('Ann')).getByText('APP')).toBeInTheDocument()
    unmount()
    show(lanesOf(rows))
    expect(document.querySelector('.us-tag')).toBeNull()
  })

  it('says a unit none of whose teams lists anyone has none, but only once every team has answered', () => {
    const { unmount } = show(lanesOf([], true))
    expect(screen.getByText('No team of this unit lists a participant.')).toBeInTheDocument()
    unmount()
    show(lanesOf([], false))
    expect(screen.queryByText('No team of this unit lists a participant.')).toBeNull()
  })

  it('says none, with no bars, when the teams that listed no one have been read or failed and none is being read', () => {
    const teams: UnitParticipants['teams'] = [
      { status: 'ready', org: 'acme', team: 'app', label: 'App', source: { kind: 'local' } },
      { status: 'failed', org: 'acme', team: 'web', label: 'Web', failure: { error: new Error('down'), at: 0 } },
    ]
    show({ ...lanesOf([], true), teams })
    expect(screen.getByText('No team of this unit lists a participant.')).toBeInTheDocument()
    expect(document.querySelectorAll('.skeleton')).toHaveLength(0)
  })

  it('shows bars where a team still being read will list its agents, and never says nobody while one is', () => {
    const reading: UnitParticipants = { ...lanesOf([], false), teams: [{ status: 'loading', org: 'acme', team: 'app', label: 'App' }] }
    const { unmount } = show(reading)
    expect(document.querySelectorAll('.skeleton').length).toBeGreaterThan(0)
    expect(screen.getByRole('status')).toHaveAttribute('aria-busy', 'true')
    expect(screen.queryByText('No team of this unit lists a participant.')).toBeNull()
    unmount()
    // The teams that have answered are listed, with bars after them for the one that has not.
    show({ ...lanesOf([row('working', { id: 'w', label: 'Wes' })], false), teams: [{ status: 'loading', org: 'acme', team: 'web', label: 'Web' }] })
    expect(rowOf('Wes')).toBeInTheDocument()
    expect(document.querySelectorAll('.skeleton').length).toBeGreaterThan(0)
  })

  it('shows no bars once every team has answered', () => {
    show(lanesOf([row('working', { id: 'w', label: 'Wes' })]))
    expect(document.querySelectorAll('.skeleton')).toHaveLength(0)
  })

  it('says it in Japanese', () => {
    show(lanesOf([row('needs-you', { id: 'n', label: 'Nan', state: 'away' })]), { locale: 'ja' })
    expect(screen.getByText('あなたの返信待ち')).toBeInTheDocument()
    expect(within(rowOf('Nan')).getByRole('img', { name: '起動していません' })).toBeInTheDocument()
  })
})
