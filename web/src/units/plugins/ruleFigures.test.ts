import type { PanelRule } from '../../api/calls/unitPlugins'
import { catalogOf } from '../../i18n/registry'
import '../../i18n/areas/all'
import { figuresOf, figureText } from './ruleFigures'

const rule = (changes: Partial<PanelRule>): PanelRule => ({ rule: 'slow', label: 'Answers within', kind: 'atMost', unit: 'seconds', state: 'ok', ...changes })

describe.each([
  ['en', { now: 'Now', limit: 'Limit', minimum: 'Minimum', none: 'No limit', noMinimum: 'No minimum', second: '2.4 s', days: '198d', count: '5' }],
  ['ja', { now: 'いま', limit: '上限', minimum: '下限', none: '上限がありません', noMinimum: '下限がありません', second: '2.4 秒', days: '198日', count: '5 件' }],
] as const)('the figures of a rule, in %s', (locale, words) => {
  const t = catalogOf(locale)
  const figures = (changes: Partial<PanelRule>) => figuresOf(rule(changes), t.unitPlugins.rules, t.durationUnits)

  it('write a span in the unit that reads best: seconds under a minute, then the duration units', () => {
    expect(figureText('seconds', '2.4', t.unitPlugins.rules, t.durationUnits)).toBe(words.second)
    expect(figureText('seconds', String(198 * 86_400), t.unitPlugins.rules, t.durationUnits)).toBe(words.days)
  })

  it('put a count in its unit and leave a figure that is not a number as the node wrote it', () => {
    expect(figureText('count', '5', t.unitPlugins.rules, t.durationUnits)).toBe(words.count)
    expect(figureText('seconds', 'soon', t.unitPlugins.rules, t.durationUnits)).toBe('soon')
  })

  it('give the measure and the limit where the node gave them', () => {
    expect(figures({ unit: 'count', measure: '5', limit: '0' })).toEqual([`${words.now} ${words.count}`, `${words.limit} ${figureText('count', '0', t.unitPlugins.rules, t.durationUnits)}`])
  })

  it('name the limit of a maximum 上限 and the limit of a minimum 下限', () => {
    const limit = figureText('count', '10', t.unitPlugins.rules, t.durationUnits)
    expect(figures({ unit: 'count', kind: 'atMost', measure: '5', limit: '10' })).toEqual([`${words.now} ${words.count}`, `${words.limit} ${limit}`])
    expect(figures({ unit: 'count', kind: 'atLeast', measure: '5', limit: '10' })).toEqual([`${words.now} ${words.count}`, `${words.minimum} ${limit}`])
  })

  it('say that a minimum with no limit has no minimum', () => {
    expect(figures({ unit: 'count', kind: 'atLeast', state: 'off', measure: '5' })).toEqual([`${words.now} ${words.count}`, words.noMinimum])
  })

  it('leave out the limit of a kind a newer node writes, for its direction is not known', () => {
    const kind = 'atMostOrSo' as PanelRule['kind']
    expect(figures({ unit: 'count', kind, measure: '5', limit: '10' })).toEqual([`${words.now} ${words.count}`])
    expect(figures({ unit: 'count', kind, state: 'off', measure: '5' })).toEqual([`${words.now} ${words.count}`])
  })

  it('give no measure for a rule that was not read, and none is made up', () => {
    expect(figures({ unit: 'count', state: 'unknown', limit: '0' })).toHaveLength(1)
    expect(figures({ unit: 'count', state: 'unknown', limit: '0' })[0]).toContain(words.limit)
  })

  it('say that a rule with no limit has none', () => {
    expect(figures({ unit: 'count', state: 'off', measure: '5' })).toEqual([`${words.now} ${words.count}`, words.none])
  })
})
