import fc from 'fast-check'
import { placedOf, placeLine, sentTextOf, textWithPlace } from './placedComment'

const COST = { id: 'cost-per-month', heading: 'Cost per month' }

describe('the line that pins a comment to a place', () => {
  it('names the place by its id and its heading on the first line, and the comment follows', () => {
    expect(textWithPlace('  Too high.  ', COST)).toBe('[place #cost-per-month: Cost per month]\nToo high.')
    expect(placeLine({ id: 'a', heading: ' Two\nlines\u202E ' })).toBe('[place #a: Two lines?]')
  })

  it('is left out with no place, and nothing is sent for no words', () => {
    expect(textWithPlace(' Fine. ', undefined)).toBe('Fine.')
    expect(sentTextOf({ text: '   ', place: COST })).toBe('')
    expect(sentTextOf({ text: 'Fine.', place: COST })).toBe('[place #cost-per-month: Cost per month]\nFine.')
    expect(sentTextOf({ text: 'Fine.' })).toBe('Fine.')
  })

  it('is read back as the place and the words', () => {
    expect(placedOf('[place #cost-per-month: Cost per month]\nToo high.')).toEqual({ place: COST, body: 'Too high.' })
    expect(placedOf('[place #a: A [b] c]\nx')).toEqual({ place: { id: 'a', heading: 'A [b] c' }, body: 'x' })
  })

  it('is not read in a text that only looks like it', () => {
    for (const text of ['[place #cost: Cost] no line break', 'Before\n[place #cost: Cost]\nx', '[place #has space: A]\nx', '[place #-a: A]\nx', '[place #a: ]\nx', '[place #a]\nx', ' [place #a: A]\nx', 'Plain words.']) {
      expect(placedOf(text), text).toEqual({ place: undefined, body: text })
    }
  })

  it('reads back, for any place of the form and any words, the place and the words as they were sent', () => {
    const id = fc.stringMatching(/^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$/)
    const heading = fc.string({ minLength: 1, maxLength: 200 }).filter((words) => words.replace(/\s+/g, ' ').trim() !== '')
    fc.assert(
      fc.property(id, heading, fc.string(), (placeId, words, text) => {
        const sent = textWithPlace(text, { id: placeId, heading: words })
        const read = placedOf(sent)
        expect(read.place?.id).toBe(placeId)
        expect(read.place?.heading).toBe(placeLine({ id: placeId, heading: words }).slice(`[place #${placeId}: `.length, -1).trim())
        expect(read.body).toBe(text.trim())
      }),
    )
  })
})
