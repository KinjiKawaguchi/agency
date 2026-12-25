import { countOfWaiting, entryName, shownCount } from './navCount'

const says = { known: (count: number) => `${count} waiting`, unreadable: 'cannot be read yet' }

describe('the count of a main entry', () => {
  it('shows the number up to 99 and "99+" above it', () => {
    expect([0, 1, 99, 100, 120].map(shownCount)).toEqual(['0', '1', '99', '99+', '99+'])
  })

  it('takes a request count that could not be read as unreadable, and never turns it into a number', () => {
    expect(countOfWaiting({ status: 'unknown' })).toEqual({ status: 'unreadable' })
    expect(countOfWaiting({ status: 'loading' })).toEqual({ status: 'loading' })
    expect(countOfWaiting({ status: 'known', count: 4 })).toEqual({ status: 'known', count: 4 })
  })

  it('names an entry by its word and the real number, or by why there is no number, and adds nothing for 0 or for a count still asked', () => {
    expect(entryName('Inbox', { status: 'known', count: 120 }, says)).toBe('Inbox, 120 waiting')
    expect(entryName('Inbox', { status: 'unreadable' }, says)).toBe('Inbox, cannot be read yet')
    expect(entryName('Inbox', { status: 'known', count: 0 }, says)).toBeUndefined()
    expect(entryName('Inbox', { status: 'loading' }, says)).toBeUndefined()
  })
})
