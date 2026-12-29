import { tabLoadersOf } from './warmPages'

const VIEWS = {
  '../pages/org-chart/ui/tabs/tasks/TasksTab.tsx': 'tasks',
  '../pages/org-chart/ui/tabs/budget/BudgetTab.tsx': 'budget',
  '../pages/org-chart/ui/tabs/goal/GoalTab.tsx': 'goal',
}

describe('the tab views a file warms', () => {
  it('are all of them when the file names none', () => {
    expect(tabLoadersOf(VIEWS)).toEqual(['tasks', 'budget', 'goal'])
  })

  it('are the ones it names, by the directory of the tab', () => {
    expect(tabLoadersOf(VIEWS, ['tasks'])).toEqual(['tasks'])
    expect(tabLoadersOf(VIEWS, ['goal', 'budget'])).toEqual(['budget', 'goal'])
  })

  it('are none for a name that is not a tab, and no tab matches by part of its name', () => {
    expect(tabLoadersOf(VIEWS, [])).toEqual([])
    expect(tabLoadersOf(VIEWS, ['task'])).toEqual([])
  })
})

describe('the time a hook has', () => {
  it('is the time a test has, as the pages a file warms in a hook were drawn inside a test', async () => {
    const config = (await import('../../vitest.config')).default
    expect(config.test?.hookTimeout).toBe(config.test?.testTimeout)
    expect(config.test?.hookTimeout).toBeGreaterThan(10_000)
  })
})
