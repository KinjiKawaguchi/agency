import type { ChartMember, ChartUnit } from '@/api/clientApi'
import { placeRowsOf, type PlaceRow } from './placeRows'

const unit = (id: string, parent?: string, head?: string): ChartUnit => ({ id, label: id.toUpperCase(), ...(parent === undefined ? {} : { parent }), ...(head === undefined ? {} : { head }), holds: { people: 0, agents: 0 } })
const member = (id: string, at?: string, heads: string[] = []): ChartMember => ({ id, label: id, kind: 'agent', heads, ...(at === undefined ? {} : { unit: at }) })
const lead = member('lead', 'web', ['web'])
const builder = member('builder', 'web')
const chart = {
  label: 'Acme',
  head: 'alice',
  units: [unit('product'), unit('screens', 'product'), unit('web', 'screens', 'lead'), unit('small', 'web'), unit('docs', 'product', 'editor')],
  members: [lead, builder, member('editor', 'web', ['docs']), member('writer', 'docs'), member('deep', 'small'), member('alice')],
}
const drawn = (rows: readonly PlaceRow[]) => rows.map(({ depth, up, name, left, post, mates }) => [depth, up, name ?? left ?? post, mates.map(({ id }) => id)])

describe('the place of a member in the org', () => {
  it('is the way from the org down to them, with who else is in their unit', () => {
    expect(drawn(placeRowsOf(chart, lead, false))).toEqual([
      [0, 0, 'Acme', []],
      [1, 0, 'PRODUCT', []],
      [2, 0, 'SCREENS', []],
      [3, 0, 'WEB', ['builder', 'editor']],
      [4, 0, { place: undefined, isHead: true }, []],
    ])
  })

  it('leaves out the middle of a long way, and names what it leaves out, until all of it is asked for', () => {
    const [deep] = chart.members.filter(({ id }) => id === 'deep')
    const short = placeRowsOf(chart, deep as ChartMember, false)
    expect(drawn(short).map(([, , what]) => what)).toEqual(['Acme', ['PRODUCT', 'SCREENS'], 'WEB', 'SMALL', { place: undefined, isHead: false }])
    expect(drawn(placeRowsOf(chart, deep as ChartMember, true)).map(([, , what]) => what)).toEqual(['Acme', 'PRODUCT', 'SCREENS', 'WEB', 'SMALL', { place: undefined, isHead: false }])
  })

  it('has a branch for each unit they head besides their own, and what the branches share stands once', () => {
    const [editor] = chart.members.filter(({ id }) => id === 'editor')
    expect(drawn(placeRowsOf(chart, editor as ChartMember, false))).toEqual([
      [0, 0, 'Acme', []],
      [1, 0, 'PRODUCT', []],
      [2, 0, 'SCREENS', []],
      [3, 0, 'WEB', ['lead', 'builder']],
      [4, 0, { place: 'main', isHead: false }, []],
      // Its line comes down past the two rows under SCREENS.
      [2, 2, 'DOCS', ['writer']],
      [3, 0, { place: 'also', isHead: true }, []],
    ])
  })

  it('is the org itself for one it put in no unit, who heads it or not', () => {
    const [alice] = chart.members.filter(({ id }) => id === 'alice')
    expect(drawn(placeRowsOf(chart, alice as ChartMember, false))).toEqual([[0, 0, 'Acme', []], [1, 0, { place: undefined, isHead: true }, []]])
    expect(drawn(placeRowsOf(chart, member('bob'), false)).at(-1)).toEqual([1, 0, { place: undefined, isHead: false }, []])
  })

  it('has every row its own key', () => {
    for (const one of chart.members) {
      const keys = placeRowsOf(chart, one, false).map(({ key }) => key)
      expect(new Set(keys).size).toBe(keys.length)
    }
  })

  it('is not known where the chart does not lead to a top', () => {
    expect(placeRowsOf(chart, member('lost', 'gone'), false)).toEqual([])
  })
})
