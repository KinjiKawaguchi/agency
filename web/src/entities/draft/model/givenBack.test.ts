import { EMPTY_DRAFT, givenBack } from './drafts'

it('keeps the extended draft when the answer’s original words are already in it', () => {
  const kept = { text: 'Original note.', choice: 'a' }
  const draft = { text: 'Original note. More words.', choice: 'b', place: { id: 'cost', heading: 'Costs' } }
  expect(givenBack(draft, kept)).toEqual(draft)
  expect(givenBack(givenBack(draft, kept), kept)).toEqual(draft)
})

const place = { id: 'costs', heading: 'What it costs' }
const other = { id: 'risk', heading: 'The risk' }

describe('a draft the outbox gives back over what was written since', () => {
  it('is the kept one when nothing was written since', () => {
    expect(givenBack(EMPTY_DRAFT, { text: 'Kept.', choice: 'a', place })).toEqual({ text: 'Kept.', choice: 'a', place })
  })

  it('puts the kept words in front of the new ones, and keeps the option picked since', () => {
    expect(givenBack({ text: 'New.', choice: 'b', place }, { text: 'Kept.', choice: 'a', place })).toEqual({ text: 'Kept.\n\nNew.', choice: 'b', place })
  })

  it('drops the place when the two sets of words are about two places, or only the new ones about one', () => {
    expect(givenBack({ text: 'New.', choice: null, place: other }, { text: 'Kept.', choice: null, place })).toStrictEqual({ text: 'Kept.\n\nNew.', choice: null })
    expect(givenBack({ text: 'New.', choice: null, place: { ...place, heading: 'What it cost' } }, { text: 'Kept.', choice: null, place })).toStrictEqual({ text: 'Kept.\n\nNew.', choice: null })
    expect(givenBack({ text: 'New.', choice: null, place: other }, { text: 'Kept.', choice: null })).toStrictEqual({ text: 'Kept.\n\nNew.', choice: null })
  })

  it('keeps the place picked since where only one side has words', () => {
    expect(givenBack({ text: ' ', choice: null, place: other }, { text: 'Kept.', choice: null, place })).toStrictEqual({ text: 'Kept.', choice: null, place: other })
    expect(givenBack({ text: 'New.', choice: null, place: other }, { text: '', choice: 'a', place })).toStrictEqual({ text: 'New.', choice: 'a', place: other })
  })

  it('does not put the new words under the place of the kept ones', () => {
    expect(givenBack({ text: 'New.', choice: null }, { text: 'Kept.', choice: null, place })).toStrictEqual({ text: 'Kept.\n\nNew.', choice: null })
  })

  it('adds no empty line for a kept decision with no words', () => {
    expect(givenBack({ text: 'New.', choice: null }, { text: '', choice: 'a' })).toEqual({ text: 'New.', choice: 'a' })
  })
})
