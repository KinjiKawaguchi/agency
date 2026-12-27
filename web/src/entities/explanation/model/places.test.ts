import fc from 'fast-check'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '../ui/page/relayWords'
import { boxesFrom, MOST_EDGE, MOST_HEADING, MOST_OPTION, MOST_PLACES, newsOf, placesFrom } from './places'

const list = (places: unknown): string => JSON.stringify(places)

describe('the places the relay lists, as the app reads them', () => {
  it('takes a list of ids and headings, its headings made printable', () => {
    expect(placesFrom(list([{ id: 'cost', heading: 'Cost' }, { id: 'option_keep-2', heading: 'Keep \u202Eit' }]))).toEqual([
      { id: 'cost', heading: 'Cost' },
      { id: 'option_keep-2', heading: 'Keep ?it' },
    ])
    expect(placesFrom('[]')).toEqual([])
  })

  it('takes nothing of a list that is wrong in any part', () => {
    const good = { id: 'cost', heading: 'Cost' }
    for (const bad of [
      'not json',
      '{}',
      list([good, { id: 'cost', heading: 'Again' }]),
      list([good, { id: 'has space', heading: 'A' }]),
      list([good, { id: '-dash', heading: 'A' }]),
      list([good, { id: 'a'.repeat(101), heading: 'A' }]),
      list([good, { id: 'x', heading: '' }]),
      list([good, { id: 'x', heading: '   ' }]),
      list([good, { id: 'x', heading: 'h'.repeat(MOST_HEADING + 1) }]),
      list([good, { id: 'x', heading: 7 }]),
      list([good, { id: 'x', heading: 'A', more: 1 }]),
      list([good, 'x']),
      list(Array.from({ length: MOST_PLACES + 1 }, (_, index) => ({ id: `p${index}`, heading: 'P' }))),
    ]) expect(placesFrom(bad), bad.slice(0, 60)).toBeUndefined()
  })
})

describe('what the relay tells of the page', () => {
  it('is its places, a pick, the end of a pick and a recommendation', () => {
    expect(newsOf(`${FROM_RELAY_ABOUT.places}[{"id":"a","heading":"A"}]`)).toEqual({ kind: 'places', places: [{ id: 'a', heading: 'A' }] })
    expect(newsOf(`${FROM_RELAY_ABOUT.picked}a`)).toEqual({ kind: 'picked', id: 'a' })
    expect(newsOf(FROM_RELAY.pickEnded)).toEqual({ kind: 'pickEnded' })
    expect(newsOf(`${FROM_RELAY_ABOUT.recommends}keep`)).toEqual({ kind: 'recommends', option: 'keep' })
    expect(newsOf(`${FROM_RELAY_ABOUT.recommends}${'k'.repeat(MOST_OPTION)}`)).toEqual({ kind: 'recommends', option: 'k'.repeat(MOST_OPTION) })
  })

  it('is nothing for any other text', () => {
    for (const bad of [
      FROM_RELAY.drawn,
      `${FROM_RELAY.pickEnded} `,
      `${FROM_RELAY_ABOUT.places}not json`,
      `${FROM_RELAY_ABOUT.picked}has space`,
      `${FROM_RELAY_ABOUT.picked}`,
      `${FROM_RELAY_ABOUT.recommends}`,
      `${FROM_RELAY_ABOUT.recommends}a\u0000b`,
      `${FROM_RELAY_ABOUT.recommends}a\u202Eb`,
      `${FROM_RELAY_ABOUT.recommends}${'k'.repeat(MOST_OPTION + 1)}`,
      'agency-page-recommendskeep',
    ]) expect(newsOf(bad), bad.slice(0, 60)).toBeUndefined()
  })

  it('is, for any text, nothing or one of the four, and a heading or an option it gives is always printable and within its bound', () => {
    const prefixes = fc.constantFrom('', FROM_RELAY.pickEnded, FROM_RELAY_ABOUT.places, FROM_RELAY_ABOUT.picked, FROM_RELAY_ABOUT.recommends, FROM_RELAY_ABOUT.boxes)
    fc.assert(
      fc.property(prefixes, fc.string({ unit: 'binary' }), (prefix, rest) => {
        const news = newsOf(prefix + rest)
        if (news === undefined) return
        if (news.kind === 'recommends') expect([...news.option].length).toBeLessThanOrEqual(MOST_OPTION)
        if (news.kind === 'places') for (const place of news.places) expect([...place.heading].length).toBeLessThanOrEqual(MOST_HEADING)
        expect(['places', 'picked', 'pickEnded', 'recommends', 'boxes']).toContain(news.kind)
      }),
    )
  })
})

// Where the listed places are drawn, as the relay says it: numbers only, whole, in bounds, one box a place. The app draws a pin by a box and by nothing else of the page.
describe('the boxes of the places, as the app reads them', () => {
  it('takes whole numbers within their bounds, one box a place', () => {
    expect(boxesFrom('[]')).toEqual([])
    expect(boxesFrom(list([['cost', 10, -20, 300, 40], ['option_keep-2', -MOST_EDGE, MOST_EDGE, 0, MOST_EDGE]]))).toEqual([
      { id: 'cost', left: 10, top: -20, width: 300, height: 40 },
      { id: 'option_keep-2', left: -MOST_EDGE, top: MOST_EDGE, width: 0, height: MOST_EDGE },
    ])
    expect(newsOf(`${FROM_RELAY_ABOUT.boxes}${list([['a', 1, 2, 3, 4]])}`)).toEqual({ kind: 'boxes', boxes: [{ id: 'a', left: 1, top: 2, width: 3, height: 4 }] })
  })

  it('takes nothing of a list that is wrong in any part', () => {
    const good = ['cost', 1, 2, 3, 4]
    for (const bad of [
      'not json',
      '{}',
      list([good, good]),
      list([good, ['has space', 1, 2, 3, 4]]),
      list([good, ['x', 1, 2, 3]]),
      list([good, ['x', 1, 2, 3, 4, 5]]),
      list([good, ['x', 1.5, 2, 3, 4]]),
      list([good, ['x', '1', 2, 3, 4]]),
      list([good, ['x', 1, 2, -1, 4]]),
      list([good, ['x', 1, 2, 3, -4]]),
      list([good, ['x', MOST_EDGE + 1, 2, 3, 4]]),
      list([good, ['x', 1, -MOST_EDGE - 1, 3, 4]]),
      list([good, ['x', 1, 2, 3, null]]),
      list([good, { id: 'x', left: 1, top: 2, width: 3, height: 4 }]),
      list(Array.from({ length: MOST_PLACES + 1 }, (_, index) => [`p${index}`, 1, 2, 3, 4])),
    ]) expect(boxesFrom(bad), bad.slice(0, 60)).toBeUndefined()
  })

  it('gives, for any list, none or boxes of the place form that are whole, in bounds and of a size of zero or more, each place once', () => {
    const entry = fc.tuple(fc.oneof(fc.string(), fc.stringMatching(/^[A-Za-z0-9][A-Za-z0-9_-]{0,5}$/)), fc.oneof(fc.integer(), fc.double()), fc.oneof(fc.integer(), fc.double()), fc.oneof(fc.integer(), fc.double()), fc.oneof(fc.integer(), fc.double()))
    fc.assert(
      fc.property(fc.array(entry, { maxLength: MOST_PLACES + 2 }), (entries) => {
        const boxes = boxesFrom(JSON.stringify(entries))
        if (boxes === undefined) return
        expect(boxes.length).toBeLessThanOrEqual(MOST_PLACES)
        expect(new Set(boxes.map((box) => box.id)).size).toBe(boxes.length)
        for (const box of boxes) {
          expect(box.id).toMatch(/^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$/)
          for (const edge of [box.left, box.top, box.width, box.height]) {
            expect(Number.isInteger(edge)).toBe(true)
            expect(Math.abs(edge)).toBeLessThanOrEqual(MOST_EDGE)
          }
          expect(box.width).toBeGreaterThanOrEqual(0)
          expect(box.height).toBeGreaterThanOrEqual(0)
        }
      }),
    )
  })
})
