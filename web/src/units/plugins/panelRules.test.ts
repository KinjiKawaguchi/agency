import sample from '../../../../testdata/plugins.sample.json' with { type: 'json' }
import type { OrgPlugins, Panel, PanelRule } from '../../api/calls/unitPlugins'
import { everyOf, isReference, markedUnits, partsOf, ruleStandingOf, rulesToKeep, standingOf } from './panelRules'

const panel = (changes: Partial<Panel>): Panel => ({ plugin: 'uptime', label: 'Uptime', reads: 'x', unit: 'app', everySeconds: 3600, state: 'ok', rules: [], ...changes })
const rule = (changes: Partial<PanelRule>): PanelRule => ({ rule: 'slow', label: 'Answers within', kind: 'atMost', unit: 'seconds', state: 'ok', ...changes })
const parts: NonNullable<Panel['parts']> = [{ type: 'text', text: 'Answered 200' }]

describe('how a panel stands', () => {
  it('says waiting, ok, stale and unreadable each as itself, with the time of the answer it has and the reason it has none', () => {
    expect(standingOf(panel({ state: 'waiting' }))).toEqual({ kind: 'waiting' })
    expect(standingOf(panel({ state: 'ok', readAt: '2026-12-03T10:00:00Z' }))).toEqual({ kind: 'ok', readAt: '2026-12-03T10:00:00Z' })
    expect(standingOf(panel({ state: 'stale', readAt: '2026-12-03T06:00:00Z' }))).toEqual({ kind: 'stale', readAt: '2026-12-03T06:00:00Z' })
    expect(standingOf(panel({ state: 'unreadable', reason: 'keyMissing' }))).toEqual({ kind: 'unreadable', reason: 'keyMissing' })
  })

  it.each(['timedOut', 'failed', 'badAnswer', 'keyMissing', 'settingsChanged'] as const)('says the reason %s as the node gave it', (reason) => {
    expect(standingOf(panel({ state: 'unreadable', reason }))).toEqual({ kind: 'unreadable', reason })
  })

  it('is never current for a state it does not know: that is a panel that cannot be read, with no reason invented', () => {
    expect(standingOf(panel({ state: 'paused' as Panel['state'], readAt: '2026-12-03T10:00:00Z', reason: 'tooBusy' as Panel['reason'] }))).toEqual({ kind: 'unreadable', reason: undefined })
  })

  it('leaves a stale panel’s time as it is: a missing time is not made up', () => {
    expect(standingOf(panel({ state: 'stale' }))).toEqual({ kind: 'stale', readAt: undefined })
  })
})

describe('the parts a panel draws', () => {
  it('are those of a current answer, and no others: a stale one is not drawn as if it were current', () => {
    expect(partsOf(panel({ state: 'ok', parts }))).toEqual(parts)
    expect(partsOf(panel({ state: 'stale', parts }))).toEqual([])
    expect(partsOf(panel({ state: 'waiting', parts }))).toEqual([])
    expect(partsOf(panel({ state: 'unreadable', parts }))).toEqual([])
    expect(partsOf(panel({ state: 'ok' }))).toEqual([])
  })

  it('leave out a mock, which no plugin may give, and keep the others', () => {
    const withMock = [...parts, { type: 'mock' as const, title: 'x', html: '<p>x</p>', fallback: 'x' }]
    expect(partsOf(panel({ state: 'ok', parts: withMock }))).toEqual(parts)
  })
})

describe('how often a panel is read', () => {
  it('is said in whole days, hours or minutes where it is exactly so, and in seconds otherwise', () => {
    expect(everyOf(86_400)).toEqual({ unit: 'days', count: 1 })
    expect(everyOf(172_800)).toEqual({ unit: 'days', count: 2 })
    expect(everyOf(3_600)).toEqual({ unit: 'hours', count: 1 })
    expect(everyOf(7_200)).toEqual({ unit: 'hours', count: 2 })
    expect(everyOf(300)).toEqual({ unit: 'minutes', count: 5 })
    expect(everyOf(5_400)).toEqual({ unit: 'minutes', count: 90 })
    expect(everyOf(301)).toEqual({ unit: 'seconds', count: 301 })
  })
})

describe('a reference', () => {
  it('is a panel whose plugin is attached to a unit above the one shown', () => {
    expect(isReference(panel({ unit: 'product' }), 'app')).toBe(true)
    expect(isReference(panel({ unit: 'app' }), 'app')).toBe(false)
  })
})

describe('where a rule stands', () => {
  it('keeps only the node’s ok as kept', () => {
    expect(ruleStandingOf(rule({ state: 'ok' }))).toBe('kept')
    expect(ruleStandingOf(rule({ state: 'broken' }))).toBe('broken')
    expect(ruleStandingOf(rule({ state: 'off' }))).toBe('off')
  })

  it('never draws unknown as kept, nor a word it does not know', () => {
    expect(ruleStandingOf(rule({ state: 'unknown' }))).toBe('unknown')
    expect(ruleStandingOf(rule({ state: 'snoozing' as PanelRule['state'] }))).toBe('unknown')
  })
})

describe('the rules a unit keeps', () => {
  it('are those of its panels in the node’s order, each with the plugin and the unit it is attached to, and a reference marked', () => {
    const panels = [panel({ unit: 'app', rules: [rule({ rule: 'slow', state: 'broken', measure: '2.4', limit: '2' })] }), panel({ plugin: 'deps', label: 'Dependency alerts', unit: 'product', rules: [rule({ rule: 'critical', state: 'unknown' }), rule({ rule: 'old', state: 'ok' })] })]
    expect(rulesToKeep(panels, 'app').map((one) => [one.plugin, one.rule.rule, one.attachedTo, one.isReference, one.standing])).toEqual([
      ['uptime', 'slow', 'app', false, 'broken'],
      ['deps', 'critical', 'product', true, 'unknown'],
      ['deps', 'old', 'product', true, 'kept'],
    ])
    expect(rulesToKeep(panels, 'app')[0]?.rule).toMatchObject({ measure: '2.4', limit: '2' })
  })

  it('are none for a unit with no panel, and for a panel with no rule', () => {
    expect(rulesToKeep([], 'app')).toEqual([])
    expect(rulesToKeep([panel({})], 'app')).toEqual([])
  })

  it('reads the node’s sample: a broken rule with its figures, and an unknown one with no measure that is not kept', () => {
    const read = rulesToKeep(sample.unit.panels as Panel[], 'app')
    expect(read.map((one) => one.standing)).toEqual(['broken', 'unknown'])
    expect(read[1]?.rule).not.toHaveProperty('measure')
  })
})

describe('the units the org tree marks', () => {
  const attachment = (unit: string, changes: Record<string, unknown>) => ({ unit, plugin: 'uptime', state: 'ok' as const, broken: 0, unknown: 0, ...changes })

  it('are those the node says marked for, and by that alone', () => {
    expect(markedUnits({ attachments: [attachment('app', { broken: 1, marked: true }), attachment('dev', { marked: true })] })).toEqual(new Set(['app', 'dev']))
  })

  it('does not mark a unit for broken rules the node did not mark, nor for unknown ones', () => {
    expect(markedUnits({ attachments: [attachment('app', { broken: 3 }), attachment('dev', { broken: 1, unknown: 2, marked: false }), attachment('lab', { unknown: 1 })] })).toEqual(new Set())
  })

  it('reads the node’s sample: the unit with a broken rule that holds `mark`, and not the one that cannot be read', () => {
    expect(markedUnits(sample.org as OrgPlugins)).toEqual(new Set(['app']))
  })
})
