import { en } from '.'
import { namesOf } from './list'

describe('names in an English sentence', () => {
  it('joins with "and", never as a list of bare names', () => {
    expect(namesOf(['App'])).toBe('App')
    expect(namesOf(['App', 'Web'])).toBe('App and Web')
    expect(namesOf(['App', 'Web', 'Lab'])).toBe('App, Web and Lab')
  })

  it('is what says which teams cannot be read', () => {
    expect(en.unitPerson.now.waiting.teamsUnread(['App', 'Web'])).toBe('App and Web cannot be read yet, so what waits there is not known.')
    expect(en.unitState.flow.unread(['App', 'Web'])).toBe('What happened in App and Web cannot be read yet.')
  })
})
