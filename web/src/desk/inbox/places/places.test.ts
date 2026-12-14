import fc from 'fast-check'
import { FROM_RELAY, FROM_RELAY_ABOUT } from '../page/relayWords'
import { MOST_HEADING, MOST_OPTION, MOST_PLACES, newsOf, placesFrom } from './places'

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
    const prefixes = fc.constantFrom('', FROM_RELAY.pickEnded, FROM_RELAY_ABOUT.places, FROM_RELAY_ABOUT.picked, FROM_RELAY_ABOUT.recommends)
    fc.assert(
      fc.property(prefixes, fc.string({ unit: 'binary' }), (prefix, rest) => {
        const news = newsOf(prefix + rest)
        if (news === undefined) return
        if (news.kind === 'recommends') expect([...news.option].length).toBeLessThanOrEqual(MOST_OPTION)
        if (news.kind === 'places') for (const place of news.places) expect([...place.heading].length).toBeLessThanOrEqual(MOST_HEADING)
        expect(['places', 'picked', 'pickEnded', 'recommends']).toContain(news.kind)
      }),
    )
  })
})
