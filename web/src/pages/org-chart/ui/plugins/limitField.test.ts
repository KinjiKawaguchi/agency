import type { PanelRule } from '@/api/calls/unitPlugins'
import { limitFieldsOf, limitsToSend, limitText, typedLimit, type LimitField } from './limitField'

const JA = { minute: '分', hour: '時間', day: '日' }
const rule = (changes: Partial<PanelRule>): PanelRule => ({ rule: 'left', label: 'Days left', kind: 'atLeast', unit: 'seconds', state: 'ok', ...changes })
const field = (changes: Partial<LimitField> = {}): LimitField => ({ rule: 'left', label: 'Days left', kind: 'atLeast', unit: 'count', held: undefined, standing: undefined, ...changes })

describe('the fields for the limits of a plugin’s rules', () => {
  it('are one for each rule, with the owner’s own limit where there is one and the rule’s own where there is none', () => {
    const rules = [rule({ limit: '604800' }), rule({ rule: 'open', kind: 'atMost', unit: 'count', limit: '3' })]
    expect(limitFieldsOf({ rules, limits: [{ rule: 'left', limit: '604800' }] })).toEqual([
      { rule: 'left', label: 'Days left', kind: 'atLeast', unit: 'seconds', held: '604800', standing: undefined },
      { rule: 'open', label: 'Days left', kind: 'atMost', unit: 'count', held: undefined, standing: '3' },
    ])
  })

  it('are none for a kind or a unit that this client does not know', () => {
    expect(limitFieldsOf({ rules: [rule({ kind: 'between' as PanelRule['kind'] }), rule({ unit: 'bytes' as PanelRule['unit'] })], limits: [] })).toEqual([])
  })
})

describe('a limit as its field shows it', () => {
  it('is the node’s number, and a span as a duration', () => {
    expect(limitText('count', '3', JA)).toBe('3')
    expect(limitText('seconds', '604800', JA)).toBe('7日')
    expect(limitText('seconds', '5400', JA)).toBe('1.5時間')
  })

  it('stays the number of seconds where the duration would be another span', () => {
    expect(limitText('seconds', '2', JA)).toBe('2')
    expect(limitText('seconds', '604801', JA)).toBe('604801')
  })
})

describe('what is typed for a limit', () => {
  it('is none when the field is empty, and the limit that is held when its text is as it was', () => {
    expect(typedLimit(field({ held: '3' }), '  ', JA)).toEqual({ is: 'none' })
    expect(typedLimit(field({ unit: 'seconds', held: '604800' }), '7日', JA)).toEqual({ is: 'limit', value: '604800' })
  })

  it('is a number in the one form the node takes, and for a span a duration or its seconds', () => {
    expect(typedLimit(field(), ' 2.5 ', JA)).toEqual({ is: 'limit', value: '2.5' })
    expect(typedLimit(field({ unit: 'seconds' }), '3日', JA)).toEqual({ is: 'limit', value: '259200' })
    expect(typedLimit(field({ unit: 'seconds' }), '30', JA)).toEqual({ is: 'limit', value: '30' })
  })

  it('is the same number without the zeros at its end, which the node does not take', () => {
    expect(['41.50', '7.0', '100.00', '0.0'].map((text) => typedLimit(field(), text, JA))).toEqual(['41.5', '7', '100', '0'].map((value) => ({ is: 'limit', value })))
    expect(typedLimit(field(), '100', JA)).toEqual({ is: 'limit', value: '100' })
    expect(typedLimit(field(), '-0.0', JA)).toEqual({ is: 'bad' })
  })

  it('is no limit otherwise: a duration is none for a number', () => {
    expect(typedLimit(field(), '3日', JA)).toEqual({ is: 'bad' })
    expect(typedLimit(field(), '07', JA)).toEqual({ is: 'bad' })
    expect(typedLimit(field({ unit: 'seconds' }), 'soon', JA)).toEqual({ is: 'bad' })
  })
})

describe('the limits that are sent', () => {
  const held = [{ rule: 'other', limit: '9' }, { rule: 'left', limit: '3' }]
  const fields = [field({ held: '3' }), field({ rule: 'open' })]
  const typed = (texts: Record<string, string>) => new Map(Object.entries(texts))

  it('are those that are held, untouched, when no field was touched: also one that has no field', () => {
    expect(limitsToSend(held, fields, typed({}), JA)).toEqual(held)
  })

  it('change the one that was typed in its place, take away the one that was emptied, and add a new one', () => {
    expect(limitsToSend(held, fields, typed({ left: '5' }), JA)).toEqual([{ rule: 'other', limit: '9' }, { rule: 'left', limit: '5' }])
    expect(limitsToSend(held, fields, typed({ left: '' }), JA)).toEqual([{ rule: 'other', limit: '9' }])
    expect(limitsToSend(held, fields, typed({ open: '1' }), JA)).toEqual([...held, { rule: 'open', limit: '1' }])
    expect(limitsToSend(held, fields, typed({ open: '' }), JA)).toEqual(held)
  })

  it('are not there while one field holds what is no limit', () => {
    expect(limitsToSend(held, fields, typed({ left: '5', open: 'x' }), JA)).toBeUndefined()
  })
})
