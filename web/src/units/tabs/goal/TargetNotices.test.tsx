import { render, screen } from '@testing-library/react'
import type { Kpi } from '../../../../../bindings/Kpi'
import type { OrgChart } from '../../../api/clientApi'
import { I18nProvider } from '../../../i18n'
import type { HeldTarget } from './heldTargets'
import { heldLineId, TargetNotices } from './TargetNotices'

const ACTIVATION: Kpi = { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' }
const REVENUE: Kpi = { id: 'revenue', label: 'Monthly revenue', kind: 'business', unit: 'money', currency: 'JPY', goodWhen: 'higher' }
const chartOf = (targets: NonNullable<OrgChart['units'][number]['targets']> | undefined): OrgChart => ({
  org: 'acme', label: 'Acme', version: 1, shape: 2, kpis: [ACTIVATION, REVENUE], members: [],
  units: [{ id: 'app', label: 'App', holds: { people: 0, agents: 0 }, ...(targets === undefined ? {} : { targets }) }],
})
const kpis = new Map([ACTIVATION, REVENUE].map((kpi) => [kpi.id, kpi]))

function show(held: readonly HeldTarget[], { chart = chartOf([{ kpi: 'activation', value: '40', by: '2027-01-31' }]), unit = 'app', locale = 'en' as 'en' | 'ja' } = {}) {
  render(<I18nProvider initial={locale}><TargetNotices held={held} chart={chart} unit={unit} findKpi={(id) => kpis.get(id)} /></I18nProvider>)
  return screen.queryAllByRole('status')
}

const SET: HeldTarget = { id: 'a', kind: 'setTarget', kpi: 'activation', value: '45', by: '2027-03-31' }

describe('the lines that say a change waits', () => {
  it('draws nothing when nothing waits', () => {
    expect(show([])).toEqual([])
  })

  it('says what is asked in the KPI’s unit, until what the target stays, and where to sign', () => {
    const [line] = show([SET])
    expect(line).toHaveTextContent("A change of the target for Activation to 45% by Mar 31, 2027 waits for the root key's signature. Until it is signed, the target stays 40%.")
    expect(line).toHaveTextContent('It is listed under Needs a signature in the inbox.')
    expect(line?.id).toBe(heldLineId('activation'))
    expect(heldLineId('activation')).toBe('target-held-activation')
  })

  it('has one line for each change, each with its own id', () => {
    const lines = show([SET, { id: 'b', kind: 'clearTarget', kpi: 'revenue' }])
    expect(lines.map((one) => one.id)).toEqual(['target-held-activation', 'target-held-revenue'])
  })

  it('says a removal waits, without a value', () => {
    const [line] = show([{ id: 'b', kind: 'clearTarget', kpi: 'activation' }])
    expect(line).toHaveTextContent("Taking the target for Activation off waits for the root key's signature. Until it is signed, the target stays 40%.")
  })

  it.each([
    { name: 'value', change: { id: 'c', kind: 'setTarget' as const, kpi: 'activation', by: '2027-03-31' } },
    { name: 'day', change: { id: 'c', kind: 'setTarget' as const, kpi: 'activation', value: '45' } },
    { name: 'value and day', change: { id: 'c', kind: 'setTarget' as const, kpi: 'activation' } },
  ])('says only that a change waits when the node gave it with no $name', ({ change }) => {
    const [line] = show([change])
    expect(line).toHaveTextContent("A change of a target waits for the root key's signature. Until it is signed, the target stays 40%.")
    expect(line).not.toHaveTextContent(/Activation to/)
  })

  it('says the unit has no target for the KPI when the chart shows none, and takes no other KPI’s for it', () => {
    const [line] = show([{ id: 'a', kind: 'setTarget', kpi: 'revenue', value: '5000000', by: '2027-06-30' }])
    expect(line).toHaveTextContent('A change of the target for Monthly revenue to ¥5,000,000 by Jun 30, 2027 waits')
    expect(line).toHaveTextContent('Until it is signed, this unit has no target for this KPI.')
    expect(line).not.toHaveTextContent('stays')
  })

  it('says the same of a unit the chart does not have, and does not fail', () => {
    const [line] = show([SET], { unit: 'gone' })
    expect(line).toHaveTextContent('Until it is signed, this unit has no target for this KPI.')
  })

  it('says a unit that has no targets at all has none', () => {
    const [line] = show([SET], { chart: chartOf(undefined) })
    expect(line).toHaveTextContent('Until it is signed, this unit has no target for this KPI.')
  })

  it('names a KPI no list has by its id, with the value as it came', () => {
    const [line] = show([{ id: 'a', kind: 'setTarget', kpi: 'churn', value: '2.5', by: '2027-03-31' }], { chart: chartOf([{ kpi: 'churn', value: '3', by: '2027-01-31' }]) })
    expect(line).toHaveTextContent('A change of the target for churn to 2.5 by Mar 31, 2027 waits')
    expect(line).toHaveTextContent('Until it is signed, the target stays 3.')
  })

  it('joins the two sentences with a space in English and with none in Japanese', () => {
    const [english] = show([SET])
    expect(english?.textContent).toContain('signature. Until')
  })

  it('says it in Japanese with the glossary’s words, the sentences joined without a space', () => {
    const [line] = show([SET], { locale: 'ja' })
    expect(line?.textContent).toContain('Activation の目標を 45%（2027年3月31日まで）にする変更が、組織の鍵の署名を待っています。署名されるまで、今の 40% のままです。')
    expect(line).toHaveTextContent('インボックスの「署名が必要」に出ています。')
  })
})
