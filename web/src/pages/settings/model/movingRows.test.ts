import { mergedRows, settledRows, type MovingRow } from './movingRows'

const same = (word: string): string => word
const here = (...words: string[]): readonly MovingRow<string>[] => words.map((item) => ({ key: item, item, phase: 'here' }))
const said = (rows: readonly MovingRow<string>[]): readonly string[] => rows.map((row) => `${row.key} ${row.phase}`)

describe('the lines of a list that moves', () => {
  it('has a new item come in its own place, and leaves the others', () => {
    expect(said(mergedRows(here('a', 'c'), ['a', 'b', 'c'], same))).toEqual(['a here', 'b coming', 'c here'])
  })

  it('keeps one that is gone where it stood, whether first, between or last', () => {
    expect(said(mergedRows(here('a', 'b', 'c'), ['b', 'c'], same))).toEqual(['a going', 'b here', 'c here'])
    expect(said(mergedRows(here('a', 'b', 'c'), ['a', 'c'], same))).toEqual(['a here', 'b going', 'c here'])
    expect(said(mergedRows(here('a', 'b', 'c'), [], same))).toEqual(['a going', 'b going', 'c going'])
  })

  it('has one that comes back while it goes stand there again', () => {
    expect(said(mergedRows(mergedRows(here('a', 'b'), ['a'], same), ['a', 'b'], same))).toEqual(['a here', 'b here'])
  })

  it('draws an item as it is now', () => {
    const rows = mergedRows([{ key: '1', item: { id: '1', name: 'old' }, phase: 'here' }], [{ id: '1', name: 'new' }], (item) => item.id)
    expect(rows[0]?.item.name).toBe('new')
  })

  it('is at rest once each move is over', () => {
    const rows = mergedRows(here('a', 'b'), ['b', 'c'], same)
    expect(said(settledRows(rows, 'coming'))).toEqual(['a going', 'b here', 'c here'])
    expect(said(settledRows(rows, 'going'))).toEqual(['b here', 'c coming'])
  })
})
