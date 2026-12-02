import { readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { UNIT_TABS } from '../unitTabs'
import { TAB_VIEWS, tabOfFile } from '.'

// The view of each tab is found from the files of this folder, so that a new tab is its own folder and edits no list.
const TABS = join(process.cwd(), 'src/units/tabs')
const foldersWithAView = readdirSync(TABS).filter((name) => statSync(join(TABS, name)).isDirectory() && readdirSync(join(TABS, name)).some((file) => /Tab\.tsx$/.test(file)))

describe('the views of the tabs of a unit’s page', () => {
  it('are the folders of the tabs directory that hold a view, and nothing is listed', () => {
    expect(Object.keys(TAB_VIEWS).sort()).toEqual(foldersWithAView.filter((name) => (UNIT_TABS as readonly string[]).includes(name)).sort())
    expect(Object.keys(TAB_VIEWS).length).toBeGreaterThan(0)
  })

  it('name a tab by the folder of its file, and no tab by a folder that is not one', () => {
    expect(tabOfFile('./state/StateTab.tsx')).toBe('state')
    expect(tabOfFile('./budget/BudgetTab.tsx')).toBe('budget')
    expect(tabOfFile('./tasks/TasksTab.tsx')).toBe('tasks')
    expect(tabOfFile('./notATab/SomeTab.tsx')).toBeUndefined()
  })
})
