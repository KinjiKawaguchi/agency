import { render, screen } from '@testing-library/react'
import type { KpiInfo, Reading, Readings } from '../api/outcomesApi'
import { I18nProvider } from '../i18n'
import { en } from '../i18n/en'
import { ReadingsSection } from '../pages/org-chart/ui/tabs/goal/ReadingsSection'
import { refusalOf } from '../pages/org-chart/ui/tabs/goal/refusal'

const count: KpiInfo = { id: 'k', label: 'Open bugs', kind: 'product', unit: 'count', goodWhen: 'lower' }
const ready: Reading = { team: 'app', epic: 'app#1', kpi: 'k', shippedOn: '2026-10-20', state: 'ready', before: { date: '2026-10-15', value: 10 }, after: { date: '2026-11-10', value: 8 }, change: -2, changeRatio: -0.2, overlapping: [] }
const readings = (...list: Reading[]): Readings => ({ org: 'acme', generatedAt: '2026-11-24T12:00:00Z', readings: list })
const read = (value: Readings) =>
  render(
    <I18nProvider initial="en">
      <ReadingsSection readings={value} kpis={[count]} teamLabels={new Map()} none="No team of this org has an aim yet, so there is nothing to read." />
    </I18nProvider>,
  )

describe('the readings', () => {
  it('names no overlap when there is none, and colours the movement by the KPI’s good direction', () => {
    read(readings(ready))
    expect(screen.queryByText(/Cannot be told apart/)).not.toBeInTheDocument()
    expect(document.querySelector('.unit-goal-move.is-better')).not.toBeNull()
    expect(document.querySelector('.unit-goal-move')).toHaveTextContent('Fell −2 (−20%)better')
  })

  it('calls a reading whose change is written as 0 unchanged, and not coloured', () => {
    read(readings({ ...ready, before: { date: '2026-10-15', value: 10 }, after: { date: '2026-11-10', value: 10.001 }, change: 0.001, changeRatio: 0.0001 }, ))
    expect(document.querySelector('.unit-goal-move')).toHaveTextContent(/^Unchanged 0/)
    expect(document.querySelector('.unit-goal-move.is-better, .unit-goal-move.is-worse')).toBeNull()
    expect(document.querySelector('.unit-goal-move')).not.toHaveTextContent('+')
  })

  it('names the overlapping work by its title where the answer has one', () => {
    read(readings({ ...ready, overlapping: ['app#2'] }, { ...ready, epic: 'app#2', epicTitle: 'Retry banner', overlapping: ['app#1'] }))
    expect(screen.getAllByText(/Cannot be told apart from: Retry banner, which shipped in the same span\./)).toHaveLength(1)
  })

  it('draws no numbers for a reading that is not ready, whatever it carries', () => {
    read(readings({ ...ready, state: 'tooEarly', readableFrom: '2026-12-04', before: undefined, after: undefined, change: undefined, changeRatio: undefined }))
    expect(document.querySelector('.unit-goal-move')).toBeNull()
    expect(screen.getByText('Too early: a change needs 14 days to show. It can be read from Dec 4.')).toBeInTheDocument()
  })

  it('says an org with no aims has nothing to read, not a spinner', () => {
    read(readings())
    expect(screen.getByText('No team of this org has an aim yet, so there is nothing to read.')).toBeInTheDocument()
  })
})

describe('what a refusing reading says when its detail is missing', () => {
  const states = en.outcomes.readings.states
  const date = (day: string): string => `<${day}>`
  const base: Reading = { team: 'app', epic: 'e', kpi: 'k', state: 'unknown', overlapping: [] }

  it('says the state cannot be shown, and guesses nothing, for a state that needs a day or a count it was not given', () => {
    for (const state of ['noBaseline', 'tooEarly', 'tooFew'] as const) {
      expect(refusalOf({ ...base, state }, states, date), state).toBe(states.unknown)
    }
    expect(refusalOf({ ...base, state: 'tooFew', points: 2 }, states, date)).toBe(states.unknown)
  })

  it('says what is missing when it has the detail', () => {
    expect(refusalOf({ ...base, state: 'noBaseline', shippedOn: '2026-11-01' }, states, date)).toBe(states.noBaseline('<2026-11-01>'))
    expect(refusalOf({ ...base, state: 'tooEarly', readableFrom: '2026-12-04' }, states, date)).toBe(states.tooEarly('<2026-12-04>'))
    expect(refusalOf({ ...base, state: 'tooFew', points: 2, needs: 3 }, states, date)).toBe(states.tooFew(2, 3))
    expect(refusalOf({ ...base, state: 'ready' }, states, date)).toBeUndefined()
  })
})
