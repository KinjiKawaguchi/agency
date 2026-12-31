import { budgetChart as chart, budgetFunding, sameFunding, teamBudget } from '@/test/unitBudget'
import { breakdownOf, overBy, sameAsOf, spendOf, teamsOf, thresholdOf } from './budgetModel'

const readings = () => teamsOf(chart, 'design').map((unit, i) => ({ unit, answer: teamBudget([10, 30, 60][i]!) }))

describe('a unit’s budget data', () => {
  it('says how much an amount is past its budget only where the money shows it', () => {
    const money = (amount: number) => `$${amount.toFixed(0)}`
    expect(overBy(130, 100, money)).toBe('$30')
    expect([overBy(100.2, 100, money), overBy(100, 100, money), overBy(40, 100, money)]).toEqual([undefined, undefined, undefined])
  })
  it('includes its team and deeply nested teams, excluding siblings and departments', () => {
    expect(teamsOf(chart, 'design').map(one => one.id)).toEqual(['design', 'product', 'lab'])
    expect(teamsOf(chart, 'research').map(one => one.id)).toEqual(['lab'])
    expect(teamsOf(chart, 'missing')).toEqual([])
  })
  it('uses the node’s week and team spend, not the org totals or a guessed unit cap', () => {
    expect(spendOf(readings())).toEqual({ amount: 100, weekStart: '2026-11-30', unread: [] })
    expect(breakdownOf(chart, 'design', readings()).map(one => [one.unit.id, one.self, one.spend.amount])).toEqual([
      ['design', true, 10], ['product', false, 30], ['research', false, 60],
    ])
  })
  it('preserves real zero but never a partial zero or an unread team as zero', () => {
    const unit = chart.units[0]!
    expect(spendOf([{ unit, answer: teamBudget(0) }]).amount).toBe(0)
    expect(spendOf([{ unit, answer: teamBudget(0, true) }])).toEqual({ unread: [unit] })
    expect(spendOf([{ unit, error: new Error('offline') }])).toEqual({ unread: [unit] })
    expect(spendOf([])).toEqual({ unread: [] })
    const partial = readings().map((one, i) => i === 2 ? { ...one, answer: teamBudget(999, true) } : one)
    expect(spendOf(partial).amount).toBe(40)
    expect(spendOf(partial).unread.map(one => one.id)).toEqual(['lab'])
    expect(breakdownOf(chart, 'design', partial)[2]!.spend.amount).toBeUndefined()
  })
  it('does not add different weeks or overflowed totals', () => {
    const units = teamsOf(chart, 'design')
    const mixed = spendOf([{ unit: units[0]!, answer: teamBudget(10) }, { unit: units[1]!, answer: teamBudget(20, false, '2026-12-07') }, { unit: units[2]! }])
    expect(mixed).toEqual({ differentWeeks: [units[0], units[1]], unread: [units[2]] })
    expect(() => spendOf(units.map(unit => ({ unit, answer: teamBudget(Number.MAX_VALUE) })))).toThrow('unit spend')
  })
  it('names only the teams that answered for another week than most teams did, and every team when no week has more', () => {
    const units = teamsOf(chart, 'design')
    const answers = (weeks: readonly string[]) => units.map((unit, i) => ({ unit, answer: teamBudget(10, false, weeks[i]!) }))
    expect(spendOf(answers(['2026-11-30', '2026-11-30', '2026-12-07']))).toEqual({ differentWeeks: [units[2]], unread: [] })
    expect(spendOf(answers(['2026-12-07', '2026-11-30', '2026-11-30']))).toEqual({ differentWeeks: [units[0]], unread: [] })
    expect(spendOf(answers(['2026-11-23', '2026-11-30', '2026-12-07']))).toEqual({ differentWeeks: units, unread: [] })
    const oneBehind = [{ unit: units[0]!, answer: teamBudget(10, false, '2026-11-30') }, { unit: units[1]!, answer: teamBudget(10, false, '2026-12-07') }, { unit: units[2]!, answer: teamBudget(10, false, '2026-12-07') }]
    expect(spendOf(oneBehind).differentWeeks).toEqual([units[0]])
    expect(spendOf(answers(['2026-11-30', '2026-11-30', '2026-11-30'])).amount).toBe(30)
  })
  it('names a same subscription by this node’s label of the other node and that node’s source label, else the ids given', () => {
    const [home, lab] = sameFunding.funding.nodes
    const sources = (node: typeof home) => node?.state === 'read' ? node.sources : []
    expect(sameAsOf(sameFunding, sources(home)[0]!)).toEqual([
      { node: '調査ノード', source: '調査チームの契約' },
      { node: 'https://far.example.test', source: 'max' },
    ])
    expect(sameAsOf(sameFunding, sources(lab).find(one => one.id === 'plan')!)).toEqual([{ node: 'このノード', source: '制作チームの契約' }])
    expect(sameAsOf(budgetFunding, sources(budgetFunding.funding.nodes[0])[0]!)).toEqual([])
  })
  it('never applies a home threshold to a source with the same id on another node', () => {
    expect(thresholdOf(budgetFunding, budgetFunding.funding.nodes[0]!, 'plan')).toBe(80)
    expect(thresholdOf(budgetFunding, budgetFunding.funding.nodes[1]!, 'plan')).toBeUndefined()
    expect(thresholdOf(budgetFunding, budgetFunding.funding.nodes[0]!, 'unknown')).toBeUndefined()
  })
})
