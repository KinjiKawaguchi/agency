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

describe('the tone of a text and of a table’s cells', () => {
  const tableWith = (tones: unknown, rows: unknown[] = [['a', '1', '2'], ['b', '3', '4']]) => base([{ type: 'table', columns: ['Name', 'X', 'Y'], rows, tones }])
  const tableOf = (parts: ReturnType<typeof modelOf>) => {
    const part = parts?.parts[0]
    if (part?.kind !== 'table') throw new Error('not a table')
    return part
  }

  it('is the word good or warn of a text, and none for any other word', () => {
    expect(modelOf(base([{ type: 'text', text: 'One.', tone: 'warn' }]))?.parts[0]).toMatchObject({ tone: 'warn' })
    expect(modelOf(base([{ type: 'text', text: 'One.', tone: 'good' }]))?.parts[0]).toMatchObject({ tone: 'good' })
    expect(modelOf(base([{ type: 'text', text: 'One.', tone: 'red' }]))?.parts[0]).toMatchObject({ tone: undefined })
    expect(modelOf(base([{ type: 'text', text: 'One.' }]))?.parts[0]).toMatchObject({ tone: undefined })
  })

  it('is told of a cell by its row and column among the body, and a cell with none has none', () => {
    const part = tableOf(modelOf(tableWith([{ row: 1, column: 2, tone: 'warn' }, { row: 0, column: 1, tone: 'good' }])))
    expect(part.tones).toEqual([[undefined, 'good', undefined], [undefined, undefined, 'warn']])
  })

  it('keeps the row it names when a row that cannot be drawn is left out before it', () => {
    const part = tableOf(modelOf(tableWith([{ row: 1, column: 1, tone: 'warn' }], [['a', '1'], ['b', '3', '4']])))
    expect(part.rows).toEqual([['b', '3', '4']])
    expect(part.tones).toEqual([[undefined, 'warn', undefined]])
  })

  it('leaves out a tone of a word it does not know, of a cell that is not there, and what is not a list', () => {
    expect(tableOf(modelOf(tableWith([{ row: 0, column: 1, tone: 'red' }, { row: 9, column: 1, tone: 'warn' }, { row: 0, column: 9, tone: 'warn' }]))).tones).toEqual([[undefined, undefined, undefined], [undefined, undefined, undefined]])
    expect(tableOf(modelOf(tableWith('warn'))).tones).toEqual([[undefined, undefined, undefined], [undefined, undefined, undefined]])
  })
})

describe('the page of an explanation', () => {
  const withPage = (page: unknown): ReturnType<typeof modelOf> => modelOf(base([], { page } as Partial<Explanation>))

  it('is its HTML as written, with its words, and counts as something to draw even when nothing else is', () => {
    const model = modelOf({ summary: '', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [], page: { html: '  <p>Hi</p>\n', fallback: 'In words.' } } as Explanation)
    expect(model?.page).toEqual({ html: '  <p>Hi</p>\n', fallback: 'In words.' })
  })

  it('has no HTML, and keeps its words, when the HTML is empty, too long, or not text', () => {
    expect(withPage({ html: '   ', fallback: 'In words.' })?.page).toEqual({ html: undefined, fallback: 'In words.' })
    expect(withPage({ html: 'x'.repeat(200_001), fallback: 'In words.' })?.page).toEqual({ html: undefined, fallback: 'In words.' })
    expect(withPage({ html: 'x'.repeat(200_000), fallback: 'In words.' })?.page?.html).toHaveLength(200_000)
    expect(withPage({ html: 7, fallback: 'In words.' })?.page).toEqual({ html: undefined, fallback: 'In words.' })
    expect(withPage({ fallback: 'In words.' })?.page).toEqual({ html: undefined, fallback: 'In words.' })
  })

  it('is nothing when it has no words to stand in for it: a page that cannot be drawn must still say what it shows', () => {
    for (const page of [{ html: '<p>Hi</p>' }, { html: '<p>Hi</p>', fallback: '  ' }, { html: '<p>Hi</p>', fallback: 3 }, 'text', null, [], 7]) {
      expect(withPage(page)?.page, JSON.stringify(page)).toBeUndefined()
    }
  })
})
