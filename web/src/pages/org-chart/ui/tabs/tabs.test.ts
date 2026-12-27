import { readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { UNIT_TABS } from '../../model/unitTabs'
import { TAB_VIEWS, accessOfView, tabOfFile } from '.'

// The view of each tab is found from the files of this folder, so that a new tab is its own folder and edits no list.
const TABS = join(process.cwd(), 'src/pages/org-chart/ui/tabs')
const foldersWithAView = readdirSync(TABS).filter((name) => statSync(join(TABS, name)).isDirectory() && readdirSync(join(TABS, name)).some((file) => /Tab\.tsx$/.test(file)))

describe('the views of the tabs of a unit’s page', () => {
  it('are the folders of the tabs directory that hold a view, and nothing is listed', () => {
    expect(Object.keys(TAB_VIEWS).sort()).toEqual(foldersWithAView.filter((name) => (UNIT_TABS as readonly string[]).includes(name)).sort())
    expect(Object.keys(TAB_VIEWS).length).toBeGreaterThan(0)
  })

  it('have a folder only for a tab, and exactly one view in it, so that a misnamed folder or file is not an empty frame in silence', () => {
    const folders = readdirSync(TABS).filter((name) => statSync(join(TABS, name)).isDirectory())
    expect(folders.length).toBeGreaterThan(0)
    for (const folder of folders) {
      expect(UNIT_TABS as readonly string[], `the folder ${folder} is not a tab of UNIT_TABS`).toContain(folder)
      const views = readdirSync(join(TABS, folder)).filter((file) => /Tab\.tsx$/.test(file))
      expect(views, `the folder ${folder} holds ${views.length} files named *Tab.tsx; a tab has exactly one`).toHaveLength(1)
    }
  })

  it('name a tab by the folder of its file, and no tab by a folder that is not one', () => {
    expect(tabOfFile('./state/StateTab.tsx')).toBe('state')
    expect(tabOfFile('./budget/BudgetTab.tsx')).toBe('budget')
    expect(tabOfFile('./tasks/TasksTab.tsx')).toBe('tasks')
    expect(tabOfFile('./notATab/SomeTab.tsx')).toBeUndefined()
  })

  it('take what a tab needs of the viewer from the hook beside its view, and from no other file of its folder', () => {
    const useTasksAccess = () => 'available' as const
    const useFundingAccess = () => 'none' as const
    const useBudgetAccess = () => 'loading' as const
    const modules = {
      './tasks/useTasksAccess.ts': { useTasksAccess, helper: useFundingAccess },
      './budget/useFundingAccess.ts': { useFundingAccess },
      './budget/useBudgetAccess.ts': { useBudgetAccess },
      './results/useResultsAccess.ts': { useSomethingElse: useFundingAccess },
    }
    expect(accessOfView('./tasks/TasksTab.tsx', modules)).toBe(useTasksAccess)
    expect(accessOfView('./budget/BudgetTab.tsx', modules), 'the file named after the view, not the first of its folder').toBe(useBudgetAccess)
    expect(accessOfView('./budget/FundingTab.tsx', modules), 'the access file is found by the name of the view').toBe(useFundingAccess)
    expect(accessOfView('./budget/OtherTab.tsx', modules), 'a hook of the folder that is not the one of the view').toBeUndefined()
    expect(accessOfView('./results/ResultsTab.tsx', modules), 'a file of the right name whose hook has another name').toBeUndefined()
    expect(accessOfView('./goal/GoalTab.tsx', modules), 'a tab with no access file is for everyone').toBeUndefined()
    expect(accessOfView('./tasks/Tasks.tsx', modules)).toBeUndefined()
  })

  it('have the access that the files of the folders say, so that the page asks the node only for the tabs that need it', () => {
    const withAccess = Object.entries(TAB_VIEWS).filter(([, entry]) => entry?.useAccess !== undefined).map(([tab]) => tab)
    const expected = foldersWithAView.filter((name) => readdirSync(join(TABS, name)).some((file) => /^use\w+Access\.ts$/.test(file) && readdirSync(join(TABS, name)).includes(file.replace(/^use(\w+)Access\.ts$/, '$1Tab.tsx'))))
    expect(withAccess.sort()).toEqual(expected.sort())
    expect(withAccess.length).toBeGreaterThan(0)
  })
})
