import { inbox as enInbox } from '../../../i18n/en/inbox'
import { inbox as jaInbox } from '../../../i18n/ja/inbox'
import { unitTasks as enTasks } from '../../../i18n/en/unitTasks'
import { unitTasks as jaTasks } from '../../../i18n/ja/unitTasks'

// The words of the tasks tab's filter buttons and chips are the inbox's, copied: a count on the button, the name of a chip's close, the name of the row of chips and the removal of
// them all. One meaning, one word: a change to the inbox's words fails here until the tab's follow.
describe.each([
  ['en', enTasks.filters, enInbox],
  ['ja', jaTasks.filters, jaInbox],
] as const)('the filter words of the tasks tab (%s)', (_locale, tasks, inbox) => {
  it('say the count on the button as the inbox does', () => {
    expect(tasks.withCount('Filter', 2)).toBe(inbox.filters.withCount('Filter', 2))
  })

  it('name the close of a chip as the inbox does', () => {
    expect(tasks.drop('Priority High')).toBe(inbox.applied.drop('Priority High'))
  })

  it('name the row of chips as the inbox does', () => {
    expect(tasks.applied).toBe(inbox.applied.label)
  })

  it('remove all of them with the inbox’s words', () => {
    expect(tasks.clearAll).toBe(inbox.applied.clear)
  })
})
