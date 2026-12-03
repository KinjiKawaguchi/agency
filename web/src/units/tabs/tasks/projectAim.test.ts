import type { Kpi } from '../../../../../bindings/Kpi'
import type { OrgChart, OrgDefinition } from '../../../api/clientApi'
import { projectAims } from './projectAim'

// Where an aim's KPI is read from. The chart lists only the KPIs a target names (docs/protocol.md, "The chart"), in the version its targets were set in; the
// definition lists every KPI of the org. A KPI on both is the chart's, so that a target is shown in the unit it was set in, and one the chart leaves out is the definition's.

const percent = (id: string, label: string): Kpi => ({ id, label, kind: 'product', unit: 'percent', goodWhen: 'higher' })
const count = (id: string, label: string): Kpi => ({ id, label, kind: 'product', unit: 'count', goodWhen: 'higher' })

/** Only what `projectAims` reads of a definition: the team `app`, whose plan aims the project `app#10` at `kpis`, and the org's KPIs. */
const definitionOf = (aimed: string[], kpis: Kpi[]): Pick<OrgDefinition, 'teams' | 'kpis'> => ({
  kpis,
  teams: [{ id: 'app', plan: { aims: aimed.map((kpi) => ({ epic: 'app#10', kpi })) } }] as unknown as OrgDefinition['teams'],
})
const chartOf = (kpis: Kpi[]): Pick<OrgChart, 'units' | 'kpis'> => ({
  kpis,
  units: [{ id: 'app', label: 'App', holds: { people: 0, agents: 0 }, targets: [{ kpi: 'activation', value: '41.5', by: '2027-03-31' }] }],
})

describe('the KPI of a project’s aim', () => {
  it('is the chart’s where both reads list it: the one the target was set in (#1896)', () => {
    const [aim] = projectAims(definitionOf(['activation'], [count('activation', 'Activation, as now')]), chartOf([percent('activation', 'Activation')]), 'app', 'app#10')
    expect(aim?.known).toStrictEqual(percent('activation', 'Activation'))
    expect(aim?.target).toStrictEqual({ kpi: 'activation', value: '41.5', by: '2027-03-31' })
  })

  it('is the definition’s where the chart leaves it out, since no target names it (#1896)', () => {
    const [aim] = projectAims(definitionOf(['signups'], [percent('activation', 'Activation'), count('signups', 'Sign-ups')]), chartOf([percent('activation', 'Activation')]), 'app', 'app#10')
    expect(aim).toStrictEqual({ kpi: 'signups', known: count('signups', 'Sign-ups') })
  })

  it('is unknown where neither read lists it (#1896)', () => {
    const [aim] = projectAims(definitionOf(['churn'], [count('signups', 'Sign-ups')]), chartOf([percent('activation', 'Activation')]), 'app', 'app#10')
    expect(aim).toStrictEqual({ kpi: 'churn' })
  })
})
