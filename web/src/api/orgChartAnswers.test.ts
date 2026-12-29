import sample from '../../../testdata/orgchart.sample.json' with { type: 'json' }
import { isInUnits, readOrgChart } from './orgChartAnswers'

type Raw = Record<string, unknown>
const copy = (): { units: Raw[]; members: Raw[] } & Raw => structuredClone(sample) as unknown as { units: Raw[]; members: Raw[] } & Raw

describe('reading the org chart the node answers', () => {
  it('reads the node’s sample as it is', () => {
    const chart = readOrgChart(sample)
    expect(chart).toEqual(sample)
    expect(chart.units.find((unit) => unit.id === 'web')?.runtimeLead).toEqual({ name: 'lead', party: 'carol' })
    expect(chart.units.find((unit) => unit.id === 'studio')?.waiting).toBeUndefined()
    expect(chart.members.find((member) => member.id === 'carol')?.team, 'the team whose view says what they are doing').toBe('web')
    expect(chart.members.find((member) => member.id === 'alice')?.team).toBeUndefined()
    expect(chart.viewer, 'the member the reader is').toBe('bob')
  })

  it('reads who may write to a team’s agents as the org says it, and nothing where it says nothing, which is not the hardware only', () => {
    const team = (chart: ReturnType<typeof readOrgChart>, id: string) => chart.units.find((unit) => unit.id === id)?.team
    const chart = readOrgChart(sample)
    expect(team(chart, 'app')?.talkCustody).toEqual(['hardware', 'browser'])
    expect(team(chart, 'app-ios')?.talkCustody).toEqual(['hardware'])
    expect(team(chart, 'web')).toEqual({ node: 'https://node.example.com' })
    const later = copy()
    later.units[2]!.team = { node: 'https://node.example.com', talkCustody: ['browser', 'passkey', 'hardware'] }
    expect(readOrgChart(later).units[2]!.team?.talkCustody, 'a custody this client does not know is left out, the rest in rank order').toEqual(['hardware', 'browser'])
  })

  it('reads each person’s role as the node says it, and none where the node leaves it out: an agent, or a node older than the field', () => {
    const chart = readOrgChart(sample)
    const role = (id: string) => chart.members.find((member) => member.id === id)?.role
    expect(role('alice')).toBe('member')
    expect(role('erin')).toBe('answerer')
    expect(role('dev-lead'), 'an agent has none').toBeUndefined()
    const older = copy()
    for (const member of older.members) delete member.role
    expect(readOrgChart(older).members.every((member) => !('role' in member)), 'not known is never member').toBe(true)
  })

  it('refuses a role that is neither member nor answerer', () => {
    const answer = copy()
    answer.members = answer.members.map((member, at) => (at === 0 ? { ...member, role: 'owner' } : member))
    expect(() => readOrgChart(answer)).toThrow('The node’s answer has a bad member role')
  })

  it('reads a chart that names no viewer, which an older node does, as one with none', () => {
    const answer = copy()
    delete answer.viewer
    expect(readOrgChart(answer).viewer).toBeUndefined()
    expect('viewer' in readOrgChart(answer)).toBe(false)
  })

  it('reads the seats each in its place, and none given as not known, which is not the same as none', () => {
    const chart = readOrgChart(sample)
    expect(chart.seats?.map((seat) => [seat.id, seat.unit])).toEqual([['frank', 'app'], ['grace', undefined]])
    const older = copy()
    delete older.seats
    expect('seats' in readOrgChart(older), 'not known is never an empty list').toBe(false)
    const none = copy()
    none.seats = []
    expect(readOrgChart(none).seats).toEqual([])
  })

  it('refuses a seat that is in no unit of the chart, or has an id that is taken', () => {
    const seats = (...given: Raw[]): Raw => ({ ...copy(), seats: given })
    const seat = (id: string, unit?: string): Raw => ({ id, label: id, ...(unit === undefined ? {} : { unit }) })
    expect(() => readOrgChart(seats(seat('new-one', 'nowhere')))).toThrow('The node’s answer has a bad seat unit')
    expect(() => readOrgChart(seats(seat('alice')))).toThrow('The node’s answer has a bad seat id')
    expect(() => readOrgChart(seats(seat('new-one'), seat('new-one', 'app')))).toThrow('The node’s answer has a bad seat twice')
    expect(() => readOrgChart({ ...copy(), seats: 'none' })).toThrow('The node’s answer has a bad seats')
  })

  it('refuses an answer it cannot draw, whole: a half-drawn chart would say what the org does not', () => {
    const refuse = (change: (chart: ReturnType<typeof copy>) => void, what: string): void => {
      const chart = copy()
      change(chart)
      expect(() => readOrgChart(chart), what).toThrow('The node’s answer has a bad')
    }
    refuse((chart) => (chart.units = 'none' as never), 'units that are no list')
    refuse((chart) => (chart.members = 'none' as never), 'members that are no list')
    refuse((chart) => delete chart.version, 'no version')
    for (const shape of [0, -1, 1.5, '2', null, true]) refuse((chart) => (chart.shape = shape as never), `a shape that is no whole number from 1: ${JSON.stringify(shape)}`)
    refuse((chart) => (chart.units = [...chart.units].reverse()), 'a unit before its parent')
    refuse((chart) => chart.units.push({ ...chart.units[0] }), 'a unit twice')
    refuse((chart) => (chart.units[1]!.head = 'nobody'), 'a unit head who is no member')
    refuse((chart) => (chart.head = 'nobody'), 'an org head who is no member')
    refuse((chart) => (chart.viewer = 'nobody'), 'a viewer who is no member')
    refuse((chart) => (chart.viewer = 'dev-lead'), 'a viewer who is an agent')
    refuse((chart) => (chart.viewer = ''), 'a viewer that is no id')
    refuse((chart) => chart.members.push({ ...chart.members[0] }), 'a member twice')
    refuse((chart) => (chart.members[1]!.reportsTo = 'nobody'), 'a member who reports to no one there is')
    refuse((chart) => (chart.members[1]!.reportsTo = chart.members[1]!.id), 'a member who reports to themselves')
    refuse((chart) => (chart.members[1]!.unit = 'nowhere'), 'a member in no unit there is')
    refuse((chart) => (chart.members[1]!.team = 'nowhere'), 'a member in a team there is none of')
    refuse((chart) => (chart.members[1]!.team = 'dev'), 'a member in a unit that has no team')
    refuse((chart) => (chart.members[1]!.heads = ['nowhere']), 'a member who heads no unit there is')
    refuse((chart) => delete chart.members[1]!.heads, 'a member with no list of the units they head')
    refuse((chart) => (chart.members[1]!.kind = 'robot'), 'a kind that is not a person or an agent')
    refuse((chart) => (chart.units[1]!.holds = { people: -1, agents: 0 }), 'a count below 0')
    refuse((chart) => (chart.units[1]!.holds = { people: 1 }), 'a count that is missing, which is not 0')
    refuse((chart) => (chart.units[1]!.waiting = 1.5), 'a waiting that is not a whole number')
    refuse((chart) => (chart.units[1]!.runtimeLead = { party: 'carol' }), 'a runtime lead with no name')
    refuse((chart) => (chart.units[1]!.team = {}), 'a team with no node')
    refuse((chart) => (chart.units[1]!.team = { node: 'https://node.example.com', talkCustody: 'hardware' }), 'a talk custody that is not a list')
    refuse((chart) => (chart.units[1]!.team = { node: 'https://node.example.com', talkCustody: [1] }), 'a talk custody that names no custody')
  })

  it('keeps a shape the node does not say left out, which a screen reads as the older chart', () => {
    const chart = copy()
    delete chart.shape
    expect(readOrgChart(chart)).not.toHaveProperty('shape')
  })

  it('keeps what the node leaves out left out: a waiting that is not there is not 0', () => {
    const chart = copy()
    delete chart.units[1]!.waiting
    expect(readOrgChart(chart).units[1]).not.toHaveProperty('waiting')
  })

  it('makes each name printable, since it is text from the org’s own definition', () => {
    const chart = copy()
    chart.label = 'Ac\u202Eme'
    chart.units[1]!.label = 'Dev\u200Belopment'
    chart.members[1]!.label = 'Dev\u202E lead'
    chart.units[4]!.runtimeLead = { name: 'le\u2066ad' }
    const read = readOrgChart(chart)
    expect(read.label).toBe('Ac?me')
    expect(read.units[1]?.label).toBe('Dev?elopment')
    expect(read.members[1]?.label).toBe('Dev? lead')
    expect(read.units[4]?.runtimeLead?.name).toBe('le?ad')
  })

  it('keeps the shape the node says, whichever it is, and leaves it out when the node says none', () => {
    expect(readOrgChart({ ...copy(), shape: 2 }).shape).toBe(2)
    expect(readOrgChart({ ...copy(), shape: 1 }).shape).toBe(1)
    // A shape of a later release is read, as it was said, and is not the one to draw as units.
    expect(readOrgChart({ ...copy(), shape: 3 }).shape).toBe(3)
    // Whatever the sample says of it, the answer of a node that says none leaves it out.
    const { shape: _said, ...unsaid } = copy()
    expect(readOrgChart(unsaid)).not.toHaveProperty('shape')
  })

  it('says only a shape of 2 is in units: any other shape the node says, and none, are not', () => {
    expect(isInUnits({ shape: 2 })).toBe(true)
    for (const shape of [1, 3, 4, undefined]) expect(isInUnits({ shape })).toBe(false)
  })
})

describe('reading the KPIs and targets of the org chart', () => {
  const activation = { id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' }
  const withTarget = (target: Raw = { kpi: 'activation', value: '41.5', by: '2027-03-31' }): ReturnType<typeof copy> => {
    const chart = copy()
    chart.kpis = [activation]
    const app = chart.units.find((unit) => unit.id === 'app') as Raw
    app.targets = [target]
    return chart
  }
  const refuses = (chart: unknown, what: string): void => expect(() => readOrgChart(chart), what).toThrow('The node’s answer has a bad')

  it('reads a unit’s target with the KPI it names, and leaves both out when the node does', () => {
    const chart = readOrgChart(withTarget())
    expect(chart.kpis).toEqual([activation])
    expect(chart.units.find((unit) => unit.id === 'app')?.targets).toEqual([{ kpi: 'activation', value: '41.5', by: '2027-03-31' }])
    expect(chart.units.find((unit) => unit.id === 'dev')?.targets, 'a unit with none has none, not an empty list').toBeUndefined()
    const bare = readOrgChart(copy())
    expect('kpis' in bare, 'a chart with no target lists no KPI').toBe(false)
  })

  it('reads a money KPI with its currency and refuses one without', () => {
    const chart = withTarget()
    const revenue: Raw = { id: 'activation', label: 'Revenue', kind: 'business', unit: 'money', currency: 'USD', goodWhen: 'higher' }
    chart.kpis = [revenue]
    expect(readOrgChart(chart).kpis?.[0]).toMatchObject({ unit: 'money', currency: 'USD' })
    delete revenue.currency
    refuses(chart, 'money with no currency')
  })

  it('refuses a target it cannot draw as the org stated it, whole', () => {
    for (const value of ['41.50', '+3', '1e3', '.5', ' 41.5', '-0', '01', '1.1234567', '1234567890123456', '', 41.5]) refuses(withTarget({ kpi: 'activation', value, by: '2027-03-31' }), `value ${String(value)}`)
    for (const by of ['2027-02-30', '2027-3-31', '2027-03-31T00:00:00Z', '', 20270331]) refuses(withTarget({ kpi: 'activation', value: '41.5', by }), `deadline ${String(by)}`)
    refuses(withTarget({ kpi: 'churn', value: '3', by: '2027-03-31' }), 'a KPI the chart does not list')
    const twice = withTarget()
    ;(twice.units.find((unit) => unit.id === 'app') as Raw).targets = [{ kpi: 'activation', value: '1', by: '2027-03-31' }, { kpi: 'activation', value: '2', by: '2027-06-30' }]
    refuses(twice, 'two targets for one KPI in a unit')
    const kpiTwice = withTarget()
    kpiTwice.kpis = [activation, activation]
    refuses(kpiTwice, 'a KPI listed twice')
    const odd = withTarget()
    odd.kpis = [{ ...activation, unit: 'lumens' }]
    refuses(odd, 'a KPI unit this client does not know')
  })

  it('keeps the figures the protocol allows, as the text they are', () => {
    for (const value of ['0', '-3', '41.5', '-0.000001', '999999999999999', '12.34']) {
      const chart = readOrgChart(withTarget({ kpi: 'activation', value, by: '2027-03-31' }))
      expect(chart.units.find((unit) => unit.id === 'app')?.targets?.[0]?.value, value).toBe(value)
    }
  })

  it('makes a KPI’s label printable, since it is text from the org’s own definition', () => {
    const chart = withTarget()
    chart.kpis = [{ ...activation, label: 'Acti\u202evation' }]
    expect(readOrgChart(chart).kpis?.[0]?.label).not.toContain('\u202e')
  })
})
