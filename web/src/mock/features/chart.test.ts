import sample from '../../../../testdata/orgchart.sample.json' with { type: 'json' }
import { readOrgChart } from '../../api/orgChartAnswers'
import { chartOf, largeChart } from './chart'

describe('the charts the mock node serves', () => {
  it('serves the node’s own sample for the org it describes, a small chart for each org `moreOrgs` adds, and nothing for another', () => {
    expect(chartOf('acme', 'sample')).toEqual({ ...sample, shape: 2 })
    expect(chartOf('nowhere', 'sample')).toBeUndefined()
    expect(chartOf('nowhere', 'large')).toBeUndefined()
    // The orgs `moreOrgs` adds have a chart the reader accepts, whole: a head, units that hold what the members say, and a line for each who reports.
    for (const org of ['lab', 'club']) {
      const chart = readOrgChart(chartOf(org, 'sample'))
      expect(chart.org).toBe(org)
      for (const unit of chart.units) {
        const inside = chart.members.filter((member) => member.unit === unit.id)
        expect(unit.holds, `${org}/${unit.id}`).toEqual({ people: inside.filter((member) => member.kind === 'person').length, agents: inside.filter((member) => member.kind === 'agent').length })
      }
    }
  })

  it('reads the sample as it is: every unit and member of it, in the order the node gave them', () => {
    const read = readOrgChart(sample)
    expect(read.units.map((unit) => unit.id)).toEqual(sample.units.map((unit) => unit.id))
    expect(read.members.map((member) => member.id)).toEqual(sample.members.map((member) => member.id))
  })

  it('makes a large chart that the reader accepts, with counts that add up as the node adds them', () => {
    const chart = readOrgChart(largeChart())
    expect(chart.members.length).toBe(1 + 5 + 5 * 4 * 5)
    const product = chart.units.find((unit) => unit.id === 'product')
    expect(product?.holds).toEqual({ people: 1, agents: chart.members.length - 1 })
    expect(product?.waiting).toBe(20)
    const team = chart.units.find((unit) => unit.id === 'dept-1-team-1')
    expect(team?.holds).toEqual({ people: 0, agents: 5 })
    expect(team?.waiting).toBe(1)
    // A lead reports to the head of the department above its team, and a department head to the org's head.
    expect(chart.members.find((member) => member.id === 'dept-1-team-1-lead')?.reportsTo).toBe('dept-1-head')
    expect(chart.members.find((member) => member.id === 'dept-1-head')?.reportsTo).toBe('alice')
    expect(chart.members.find((member) => member.id === 'alice')?.reportsTo).toBeUndefined()
  })

  it('says the shape of the org: in units for the sample, the large org and the partial one, and what the modes `shape1`, `shape3` and `noShape` say otherwise', () => {
    for (const which of ['sample', 'large', 'partial'] as const) expect(chartOf('acme', which)?.shape, which).toBe(2)
    expect(chartOf('acme', 'shape1')?.shape).toBe(1)
    expect(chartOf('acme', 'shape3')?.shape).toBe(3)
    expect(chartOf('acme', 'noShape')).not.toHaveProperty('shape')
    // Only the shape differs: the same units and members.
    expect(chartOf('acme', 'shape1')?.units).toEqual(chartOf('acme', 'sample')?.units)
    expect(chartOf('lab', 'noShape')?.members).toEqual(chartOf('lab', 'sample')?.members)
  })
})

describe('the chart with targets that the mock node serves', () => {
  it('lists the KPIs its targets name and no other, in a chart the reader accepts, and leaves the sample without them', () => {
    const chart = readOrgChart(chartOf('acme', 'goals'))
    const named = new Set(chart.units.flatMap((unit) => unit.targets ?? []).map((target) => target.kpi))
    expect(new Set((chart.kpis ?? []).map((kpi) => kpi.id))).toEqual(named)
    expect(readOrgChart(chartOf('acme', 'sample')).kpis, 'the sample is the node’s own, which has none').toBeUndefined()
    expect(chartOf('lab', 'goals')?.kpis, 'another org has none').toBeUndefined()
  })
})
