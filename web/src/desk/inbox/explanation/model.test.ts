import type { Explanation } from '../../../api/teamview'
import { explanationKey } from './explanationKey'
import { modelOf, numberText, wideFlagsOf } from './model'

const base = (parts: unknown[], extra: Partial<Explanation> = {}): Explanation => ({ summary: 'Decide it.', background: { about: 'About.', whyNow: '', ifNobodyDecides: '' }, parts: parts as Explanation['parts'], ...extra })

describe('a number of bars', () => {
  it('is written from its digits, with no float in between', () => {
    expect(numberText(74, 1)).toBe('7.4')
    expect(numberText(5, 2)).toBe('0.05')
    expect(numberText(1234, 3)).toBe('1.234')
    expect(numberText(12, 0)).toBe('12')
  })
})

describe('what is drawn of an explanation', () => {
  it('leaves out a part of a type this client does not know, and keeps the rest in the order given', () => {
    const model = modelOf(base([{ type: 'text', text: 'One.' }, { type: 'hologram', title: 'Later' }, { type: 'source', text: 'Two.' }]))
    expect(model?.parts.map((part) => part.kind)).toEqual(['text', 'source'])
  })

  it('leaves out a text with nothing in it, with its heading, and a part with nothing to draw', () => {
    const model = modelOf(
      base([
        { type: 'text', title: 'Empty heading', text: '  ' },
        { type: 'delta', title: 'No rows', rows: [] },
        { type: 'table', title: 'No rows either', columns: ['', 'A'], rows: [] },
        { type: 'bars', title: 'No items', items: [] },
        { type: 'checklist', title: 'Nothing to check', items: [] },
        { type: 'caution', text: '' },
      ]),
    )
    expect(model?.parts).toEqual([])
  })

  it('has no background heading for a background that has nothing in it, and no explanation when nothing is left', () => {
    expect(modelOf(base([], { background: { about: '', whyNow: '  ', ifNobodyDecides: '', terms: [] } }))?.background).toEqual({ about: undefined, whyNow: undefined, ifNobodyDecides: undefined, terms: [] })
    expect(modelOf({ summary: '', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [] })).toBeUndefined()
    expect(modelOf(undefined)).toBeUndefined()
  })

  it('fills a bar that is over `max`, and scales to the largest item when there is no `max`', () => {
    const over = modelOf(base([{ type: 'bars', items: [{ label: 'A', value: 1500 }, { label: 'B', value: 500 }], max: 1000, decimals: 1 }]))
    expect(over?.parts[0]).toMatchObject({ kind: 'bars', items: [{ number: '150.0', fill: 1 }, { number: '50.0', fill: 0.5 }] })
    const scaled = modelOf(base([{ type: 'bars', items: [{ label: 'A', value: 20 }, { label: 'B', value: 5 }] }]))
    expect(scaled?.parts[0]).toMatchObject({ items: [{ fill: 1 }, { fill: 0.25 }] })
    const zero = modelOf(base([{ type: 'bars', items: [{ label: 'A', value: 0 }] }]))
    expect(zero?.parts[0]).toMatchObject({ items: [{ number: '0', fill: 0 }] })
  })

  it('skips a bar whose value is not a whole non-negative number', () => {
    const model = modelOf(base([{ type: 'bars', items: [{ label: 'Float', value: 1.5 }, { label: 'Negative', value: -1 }, { label: 'Fine', value: 3 }] }]))
    expect(model?.parts[0]).toMatchObject({ items: [{ label: 'Fine' }] })
  })

  it('reads a `delta` effect it does not know as none', () => {
    const model = modelOf(base([{ type: 'delta', rows: [{ label: 'A', from: '1', to: '2', effect: 'better' }, { label: 'B', from: '1', to: '2', effect: 'sideways' }, { label: 'C', from: '1', to: '2' }] }]))
    expect(model?.parts[0]).toMatchObject({ rows: [{ effect: 'better' }, { effect: undefined }, { effect: undefined }] })
  })

  it('marks a recommended column only when it is one of the columns after the first', () => {
    const table = (recommended: number) => modelOf(base([{ type: 'table', columns: ['', 'A', 'B'], rows: [['x', '1', '2']], recommended }]))?.parts[0]
    expect(table(2)).toMatchObject({ recommended: 2 })
    expect(table(0)).toMatchObject({ recommended: undefined })
    expect(table(3)).toMatchObject({ recommended: undefined })
  })

  it('skips a table row that has not as many cells as there are columns, and a table that is left with none', () => {
    expect(modelOf(base([{ type: 'table', columns: ['', 'A'], rows: [['x']] }]))?.parts).toEqual([])
    expect(modelOf(base([{ type: 'table', columns: ['', 'A'], rows: [['x', '1'], ['y']] }]))?.parts[0]).toMatchObject({ rows: [['x', '1']] })
  })

  it('makes every text printable: a character that hides or reorders a line is a mark, and the line breaks of a text stay', () => {
    const RLO = String.fromCodePoint(0x202e)
    const model = modelOf(base([{ type: 'text', title: `T${RLO}`, text: `a${RLO}b\nc` }, { type: 'table', columns: ['', `C${RLO}`], rows: [[`R${RLO}`, `v${RLO}`]] }], { summary: `S${RLO}` }))
    expect(model?.summary).toBe('S?')
    expect(model?.parts[0]).toMatchObject({ title: 'T?', text: 'a?b\nc' })
    expect(model?.parts[1]).toMatchObject({ columns: ['', 'C?'], rows: [['R?', 'v?']] })
  })

  it('does not fail on a part that is not an object, or that lacks what it is drawn from', () => {
    expect(() => modelOf(base([null, 'text', 3, { type: 'delta' }, { type: 'table' }, { type: 'bars', items: 'no' }, { type: 'checklist', items: [null] }]))).not.toThrow()
    expect(modelOf(base([null, { type: 'delta' }]))?.parts).toEqual([])
  })
})

describe('the key of an explanation', () => {
  it('is the same for the same explanation, and differs for one that was replaced', () => {
    expect(explanationKey(base([]))).toBe(explanationKey(base([])))
    expect(explanationKey(base([]))).not.toBe(explanationKey(base([{ type: 'source', text: 'New.' }])))
    expect(explanationKey(undefined)).not.toBe(explanationKey(base([])))
  })
})

describe('which parts are drawn across the whole width', () => {
  it('has a small part that stands alone between wide ones fill the row, and small parts side by side share it', () => {
    const flags = (parts: unknown[]) => wideFlagsOf(modelOf(base(parts))?.parts ?? [])
    const delta = { type: 'delta', rows: [{ label: 'A', from: '1', to: '2' }] }
    const bars = { type: 'bars', items: [{ label: 'A', value: 1 }] }
    const text = { type: 'text', text: 'T' }
    expect(flags([text, delta, text])).toEqual([true, true, true])
    expect(flags([text, delta, bars, text])).toEqual([true, false, false, true])
    expect(flags([delta])).toEqual([true])
  })
})
