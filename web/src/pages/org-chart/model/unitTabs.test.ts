import { tabOf, UNIT_TABS } from './unitTabs'

describe('the tab an address names', () => {
  it.each(UNIT_TABS)('is the tab itself: %s', (tab) => {
    expect(tabOf(tab)).toBe(tab)
  })

  it('is the one that holds what a tab of an older address held', () => {
    expect(tabOf('results')).toBe('goal')
    expect(tabOf('state')).toBe('tasks')
  })

  it.each([undefined, 'nowhere', 'toString', 4])('is the first for a name that is none: %s', (value) => {
    expect(tabOf(value)).toBe('tasks')
  })
})
