import { EMPTY_DRAFT, givenBack } from './drafts'

const place = { id: 'costs', heading: 'What it costs' }
const other = { id: 'risk', heading: 'The risk' }

describe('a draft the outbox gives back over what was written since', () => {
  it('is the kept one when nothing was written since', () => {
    expect(givenBack(EMPTY_DRAFT, { text: 'Kept.', choice: 'a', place })).toEqual({ text: 'Kept.', choice: 'a', place })
  })

  it('puts the kept words in front of the new ones, and keeps the option and the place picked since', () => {
    expect(givenBack({ text: 'New.', choice: 'b', place: other }, { text: 'Kept.', choice: 'a', place })).toEqual({ text: 'Kept.\n\nNew.', choice: 'b', place: other })
  })

  it('does not put the new words under the place of the kept ones', () => {
    expect(givenBack({ text: 'New.', choice: null }, { text: 'Kept.', choice: null, place })).toStrictEqual({ text: 'Kept.\n\nNew.', choice: null })
  })

  it('adds no empty line for a kept decision with no words', () => {
    expect(givenBack({ text: 'New.', choice: null }, { text: '', choice: 'a' })).toEqual({ text: 'New.', choice: 'a' })
  })
})
