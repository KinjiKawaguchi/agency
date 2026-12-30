import type { Reading, TargetFigure } from '@/api/outcomesApi'
import { chartOf } from '@/mock/features/chart'
import { countsOf, daysTo, reachOf, toldBy } from './figureModel'
import { targetsBelow } from './goalModel'

const target = { kpi: 'activation', value: '50', by: '2027-03-31' }
const figureOf = (first: number, latest: number): TargetFigure => ({ kpi: 'activation', figure: 'known', first: { date: '2026-09-01', value: first }, latest: { date: '2026-11-01', value: latest }, points: [], work: [] })
const unknown: TargetFigure = { kpi: 'activation', figure: 'notLinked', points: [], work: [] }

describe('the days to a target', () => {
  it('are whole days, and less than 0 for a day that has passed', () => {
    expect(daysTo('2027-03-31', '2027-03-01')).toBe(30)
    expect(daysTo('2027-03-31', '2027-03-31')).toBe(0)
    expect(daysTo('2027-03-31', '2027-04-02')).toBe(-2)
  })
})

describe('how far a unit has come to its target', () => {
  it('is met at the target or past it, by the way the KPI says is better', () => {
    expect(reachOf(target, figureOf(40, 50), 'higher', '2026-11-24')).toEqual({ isMet: true, isLate: false, share: 1 })
    expect(reachOf(target, figureOf(60, 50), 'lower', '2026-11-24')).toEqual({ isMet: true, isLate: false, share: 1 })
    expect(reachOf(target, figureOf(40, 45), 'higher', '2026-11-24')).toEqual({ isMet: false, isLate: false, share: 0.5 })
    expect(reachOf(target, figureOf(60, 55), 'lower', '2026-11-24')).toEqual({ isMet: false, isLate: false, share: 0.5 })
  })

  it('is late only after the date, and only without the target reached', () => {
    expect(reachOf(target, figureOf(40, 45), 'higher', '2027-03-31')?.isLate).toBe(false)
    expect(reachOf(target, figureOf(40, 45), 'higher', '2027-04-01')?.isLate).toBe(true)
    expect(reachOf(target, figureOf(40, 51), 'higher', '2027-04-01')?.isLate).toBe(false)
  })

  it('keeps its share between none and all of the way', () => {
    expect(reachOf(target, figureOf(40, 30), 'higher', '2026-11-24')?.share).toBe(0)
    expect(reachOf(target, figureOf(50, 45), 'higher', '2026-11-24')?.share).toBe(0)
  })

  it('says nothing where the unit has no number, or the KPI no better way', () => {
    expect(reachOf(target, unknown, 'higher', '2028-01-01')).toBeUndefined()
    expect(reachOf(target, figureOf(40, 60), undefined, '2028-01-01')).toBeUndefined()
  })
})

describe('the counts of the units below', () => {
  const chart = chartOf('acme', 'goals')
  if (chart === undefined) throw new Error('the goals chart is part of the mock node')
  const below = targetsBelow(chart, 'product')
  const figures: Record<string, TargetFigure> = { 'dev/lead-time': unknown, 'app/activation': figureOf(36, 42) }

  it('are of those met, those past their date, and those nothing tells of', () => {
    expect(countsOf(below, (unit, kpi) => figures[`${unit}/${kpi}`], '2026-11-24')).toEqual({ met: 1, late: 0, unknown: 1 })
    expect(countsOf(below, (unit) => (unit === 'app' ? figureOf(36, 40) : unknown), '2027-04-01')).toEqual({ met: 0, late: 1, unknown: 1 })
    // A number whose KPI says no better way this client knows is neither met nor unknown.
    const eitherWay = below.map((one) => ({ ...one, targets: one.targets.map(({ kpi, target }) => ({ kpi: { ...kpi, goodWhen: 'sideways' as typeof kpi.goodWhen }, target })) }))
    expect(countsOf(eitherWay, () => figureOf(36, 42), '2026-11-24')).toEqual({ met: 0, late: 0, unknown: 0 })
  })

  it('are not said when the answer leaves a target out', () => {
    expect(countsOf(below, (unit, kpi) => (unit === 'dev' ? undefined : figures[`${unit}/${kpi}`]), '2026-11-24')).toBeUndefined()
  })
})

describe('the finished work a card already says', () => {
  const work = (more: Partial<Reading>): Reading => ({ team: 'app', epic: 'app#12', kpi: 'activation', state: 'ready', overlapping: [], ...more })
  const day = (value: number) => ({ date: '2026-10-04', value })
  const onCard = (one: Reading) => toldBy([{ kpi: 'activation', figure: 'known', points: [], work: [one] }])

  it('is told with its numbers, or with the day they will be known', () => {
    const numbers = work({ shippedOn: '2026-10-05', before: day(1), after: { date: '2026-10-19', value: 2 } })
    const dated = work({ state: 'tooEarly', readableFrom: '2026-12-01' })
    expect(onCard(numbers)(numbers)).toBe(true)
    expect(onCard(dated)(dated)).toBe(true)
  })

  it('requires the finish date between the readings to describe an effect', () => {
    const pair = { before: day(1), after: { date: '2026-10-19', value: 2 } }
    const sameDay = work({ ...pair, shippedOn: pair.before.date })
    expect(onCard(sameDay)(sameDay)).toBe(true)
    for (const one of [work(pair), work({ ...pair, shippedOn: '2026-10-03' }), work({ ...pair, shippedOn: '2026-10-19' })]) {
      expect(onCard(one)(one)).toBe(false)
    }
  })

  it('is not told where the card can only call it unknown, so that why is said elsewhere', () => {
    for (const one of [work({}), work({ before: day(1) }), work({ state: 'tooEarly' }), work({ state: 'noBaseline' }), work({ state: 'notShipped' })]) {
      expect(onCard(one)(one)).toBe(false)
    }
  })

  it('is one team’s work on one KPI, and no other’s', () => {
    const numbers = work({ shippedOn: '2026-10-05', before: day(1), after: { date: '2026-10-19', value: 2 } })
    const isTold = onCard(numbers)
    expect([work({ team: 'web' }), work({ epic: 'app#13' }), work({ kpi: 'revenue' })].map(isTold)).toEqual([false, false, false])
    expect(toldBy([])(numbers)).toBe(false)
  })
})
