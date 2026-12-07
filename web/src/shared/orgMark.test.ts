import { placeLabel } from './orgMark'

describe('the place a thing is from', () => {
  it('names the org too only for someone who belongs to more than one', () => {
    expect(placeLabel('Lab', 'Notebook', true)).toBe('Lab / Notebook')
    expect(placeLabel('Lab', 'Notebook', false)).toBe('Notebook')
  })
})
