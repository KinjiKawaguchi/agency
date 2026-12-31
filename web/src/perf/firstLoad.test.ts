import { existsSync, readFileSync, statSync } from 'node:fs'
import { dirname, join, normalize, relative } from 'node:path'
import { FRAME_ICONS, ICON_NAMES } from '../icons/names'

// What the script every page loads holds is what `main.tsx` imports, and what those import, as far as a plain `import` goes (a `import()` is a
// screen that loads when it is asked for, and an `import type` is gone when the code is built). A file of a screen's folder that gets into that
// script by an import of the frame, or of another screen, weighs on every page: one feature's hook that imports another's pulled 1.9 kB
// into it once. The folders of the screens that load on demand may put into the first load only the files below, which are small, need nothing
// of their screen, and are read by the frame (the menu's entries, a face, a period, the inbox's skeleton, which stands while the inbox is
// fetched, its styles, the two indexes that fetch the chart and the pages of the organization, and the two files that give out a person's face and
// state and hold nothing themselves); a new one is a decision, said here.
const SCREEN_FOLDERS = ['entities/person', 'costs', 'pages/org-chart', 'metrics', 'pages/inbox', 'pages/org-pages']
const ALLOWED = [
  'entities/person/@x/request.ts',
  'entities/person/index.ts',
  'entities/person/model/identity.ts',
  'entities/person/model/state.ts',
  'entities/person/model/viewer.ts',
  'entities/person/ui/Face.tsx',
  'pages/inbox/index.ts',
  'pages/inbox/ui/InboxSkeleton.tsx',
  'pages/inbox/ui/styles.ts',
  'pages/org-chart/index.ts',
  'pages/org-pages/index.ts',
]

const SRC = join(process.cwd(), 'src')

function resolve(from: string, spec: string): string | undefined {
  const base = spec.startsWith('@/') ? join(SRC, spec.slice(2)) : normalize(join(dirname(from), spec))
  return ['.ts', '.tsx', '/index.ts', '/index.tsx', ''].map((end) => base + end).find((one) => existsSync(one) && statSync(one).isFile())
}

/** What the static imports of a source name (not type imports, not `import()`, not a package): a relative path, or one from `src/` as `@/…`. */
function specsOf(text: string): string[] {
  return [...text.matchAll(/(?:^|\n)\s*(?:import|export)\s+(?!type\b)[^'"\n]*?\sfrom\s+['"]((?:\.|@\/)[^'"]*)['"]/g), ...text.matchAll(/(?:^|\n)\s*import\s+['"]((?:\.|@\/)[^'"]*)['"]/g)].map((found) => found[1] ?? '')
}

/** The packages that a source names in its static imports, by the name of the package alone (`@base-ui/react/input` is `@base-ui/react`). */
const packagesOf = (text: string): string[] =>
  [...text.matchAll(/(?:^|\n)\s*(?:import|export)\s+(?!type\b)(?:[^'"]*?\sfrom\s+)?['"]((?:@[\w-]+\/)?[\w][\w.-]*)(?:\/[^'"]*)?['"]/g)].map((found) => found[1] ?? '')

/** Whether a file is in the folder of a screen that loads on demand. */
const isOfScreen = (file: string): boolean => SCREEN_FOLDERS.some((folder) => file.startsWith(`${folder}/`))

/** The files that the static imports of a file name. */
const importsOf = (file: string): string[] => specsOf(readFileSync(file, 'utf8')).flatMap((spec) => resolve(file, spec) ?? [])

function firstLoad(entry: string): Set<string> {
  const seen = new Set<string>()
  const pending = [entry]
  for (let file = pending.pop(); file !== undefined; file = pending.pop()) {
    if (seen.has(file)) continue
    seen.add(file)
    if (/\.tsx?$/.test(file)) pending.push(...importsOf(file))
  }
  return seen
}

describe('the static imports of a source', () => {
  it('are the relative ones and the ones from `src/`, in either quotes', () => {
    const text = `import { a } from './a'\nimport { Button } from "@/shared/ui/button"\nimport "@/shared/ui/theme.css"\nexport { b } from '../b'\nimport type { C } from './c'\nimport { cn } from "cn"\nconst d = import('./d')`
    expect(specsOf(text)).toEqual(['./a', '@/shared/ui/button', '../b', '@/shared/ui/theme.css'])
    expect(resolve(join(SRC, 'main.tsx'), '@/shared/ui/button')).toBe(join(SRC, 'shared/ui/button.tsx'))
  })
})

describe('the packages of a source', () => {
  it('are named by the package, in a plain import of one line or of several, and not in a type import, an `import()` or a path of `src/`', () => {
    const text = `import { Input } from '@base-ui/react/input'\nimport { cn } from "cn"\nimport {\n  cva,\n} from 'class-variance-authority'\nimport type { A } from 'a'\nimport { b } from '@/b'\nimport { c } from './c'\nconst d = import('d')`
    expect(packagesOf(text)).toEqual(['@base-ui/react', 'cn', 'class-variance-authority'])
  })
})

describe('what the inbox waits for before it is drawn', () => {
  const files = [...firstLoad(join(SRC, 'pages/inbox/ui/DeskPage.tsx'))].map((file) => relative(SRC, file))

  it('holds none of the packages that the common parts are built on: the controls over the list bring them, after the list', () => {
    const packages = new Set(files.filter((file) => /\.tsx?$/.test(file)).flatMap((file) => packagesOf(readFileSync(join(SRC, file), 'utf8'))))
    expect([...packages].filter((name) => name.startsWith('@base-ui/') || ['cn', 'class-variance-authority'].includes(name))).toEqual([])
    // The walk reaches the list, and reads packages.
    expect(files).toContain('pages/inbox/ui/list/InboxList.tsx')
    expect([...packages]).toContain('react')
  })

  it('loads the request controls with the inbox and keeps the skeleton in the first stylesheet', () => {
    const frame = firstLoad(join(SRC, 'main.tsx'))
    expect(frame).toContain(join(SRC, 'pages/inbox/ui/frame.css'))
    for (const item of ['pages/inbox/ui/request/item.css', 'pages/inbox/ui/desk.css']) {
      expect(frame).not.toContain(join(SRC, item))
      expect(files).toContain(item)
    }
  })

  it('does not hold the controls, nor what their two menus show', () => {
    const after = ['pages/inbox/ui/list/controls/InboxControls.ts', 'pages/inbox/ui/list/controls/SearchAndKinds.tsx', 'pages/inbox/ui/list/narrow/Narrow.tsx', 'pages/inbox/ui/list/narrow/FilterTree.tsx', 'pages/inbox/ui/list/narrow/SortChoice.tsx', 'pages/inbox/ui/list/narrow/pick.css', 'shared/ui/pick-tree.tsx', 'shared/ui/pick-tree.css', 'shared/ui/checkbox.tsx', 'shared/ui/radio-group.tsx']
    expect(files.filter((file) => after.includes(file))).toEqual([])
  })
})

describe('what the tasks tab waits for before its list is drawn', () => {
  const files = [...firstLoad(join(SRC, 'pages/org-chart/ui/tabs/tasks/TasksTab.tsx'))].map((file) => relative(SRC, file))
  const tasks = (name: string): string => `pages/org-chart/ui/tabs/tasks/${name}`

  it('does not hold the controls over the list, nor what is opened from it', () => {
    const after = [...['TasksTools.ts', 'TaskFilters.tsx', 'TaskViews.tsx', 'TaskDetail.tsx', 'ProjectDetail.tsx', 'TaskBoard.tsx', 'progress/ProjectsProgress.tsx'].map(tasks), 'shared/ui/button.tsx', 'shared/ui/toggle.tsx', 'shared/ui/toggle-group.tsx', 'shared/ui/checkbox.tsx', 'shared/ui/native-select.tsx']
    expect(files.filter((file) => after.includes(file))).toEqual([])
    // The walk reaches the list.
    expect(files).toContain(tasks('TaskTree.tsx'))
  })
})

describe('what the script every page loads holds', () => {
  const loaded = [...firstLoad(join(SRC, 'main.tsx'))].map((file) => relative(SRC, file))

  it('holds, of the folders of the screens that load on demand, only the files that the frame reads', () => {
    const held = loaded.filter((file) => isOfScreen(file) && /\.tsx?$/.test(file)).sort()
    expect(held).toEqual(ALLOWED)
  })

  it('does not hold a screen’s page, which is loaded when its screen is asked for', () => {
    expect(loaded.filter((file) => /Page\.tsx$/.test(file) && isOfScreen(file))).toEqual([])
  })

  it('holds none of the packages that the common parts are built on: they come with the first screen that draws one', () => {
    const packages = new Set(loaded.filter((file) => /\.tsx?$/.test(file)).flatMap((file) => packagesOf(readFileSync(join(SRC, file), 'utf8'))))
    expect([...packages].filter((name) => name.startsWith('@base-ui/') || ['cn', 'class-variance-authority'].includes(name))).toEqual([])
    // The walk does read packages: one that the frame is built on is there.
    expect([...packages]).toContain('react')
  })

  it('keeps push registration in the frame and loads the subscription controls with settings', () => {
    expect(loaded).toContain('app/pwa/WebPushRegistration.tsx')
    expect(loaded).not.toContain('pages/settings/model/useWebPush.ts')
    expect(firstLoad(join(SRC, 'pages/settings/ui/SettingsPage.tsx'))).toContain(join(SRC, 'pages/settings/model/useWebPush.ts'))
  })

  it('leaves the notices and their words out: they draw nothing, and come after the first screen', () => {
    expect(loaded).toContain('notifications/LateNotices.tsx')
    const ofNotices = [...firstLoad(join(SRC, 'notifications/Notices.tsx'))].map((file) => relative(SRC, file))
    expect(ofNotices).toEqual(expect.arrayContaining(['notifications/engine.ts', 'notifications/present.ts', 'i18n/areas/notices.ts', 'i18n/en/notices.ts', 'i18n/ja/notices.ts']))
    expect(loaded.filter((file) => (file.startsWith('notifications/') && file !== 'notifications/LateNotices.tsx') || /^i18n\/(areas|en|ja)\/notices\.ts$/.test(file))).toEqual([])
    // Blocked work is announced without the catalog of participants and work.
    expect(ofNotices.filter((file) => /^i18n\/(areas|en|ja)\/people\.ts$/.test(file))).toEqual([])
  })

  it('leaves the unit budget calls and rendering in the lazy tab', () => {
    expect(loaded.filter(file => file.startsWith('pages/org-chart/ui/tabs/budget/'))).toEqual([])
  })

  it('does not hold the readers of the answers of a screen that loads on demand, the claim page, nor the words of the changes that wait for the root key: each is fetched with what asks for it', () => {
    const lazy = [
      'api/activityAnswers.ts',
      'api/budgetAnswers.ts',
      'api/conversationAnswers.ts',
      'api/historyAnswers.ts',
      'api/membersAnswers.ts',
      'api/metricsAnswers.ts',
      'api/orgChartAnswers.ts',
      'api/outcomesAnswers.ts',
      'api/ticketsAnswers.ts',
      'pages/claim/ui/ClaimPage.tsx',
      'pages/claim/model/useClaim.ts',
      'i18n/areas/claim.ts',
      'i18n/areas/inboxPage.ts',
      'i18n/areas/requestText.ts',
      'i18n/en/nativeInbox.ts',
      'i18n/ja/nativeInbox.ts',
      'i18n/en/requestText.ts',
      'i18n/ja/requestText.ts',
      'i18n/areas/rootChanges.ts',
      'i18n/en/rootChanges.ts',
      'i18n/en/inbox.ts',
      'i18n/ja/inbox.ts',
      'i18n/ja/rootChanges.ts',
    ]
    expect(loaded.filter((file) => lazy.includes(file))).toEqual([])
  })

  it('names no icon but those of the frame: the drawings of the others come with the pages', () => {
    // The names of icons that these files write for something else.
    const OTHER_THINGS = ['pages/org-pages/index.ts: history', 'shared/Toasts.tsx: info', 'shared/lib/trials.ts: joined']
    const files = loaded.filter((file) => /\.tsx?$/.test(file) && !/^(api|i18n)\/|^icons\/names\.ts$/.test(file))
    const named = files.flatMap((file) => {
      const words = new Set([...readFileSync(join(SRC, file), 'utf8').matchAll(/['"]([a-z-]+)['"]/g)].map((found) => found[1] ?? ''))
      return ICON_NAMES.filter((name) => words.has(name)).map((name) => ({ file, name }))
    })
    expect(named.filter(({ file, name }) => !FRAME_ICONS.includes(name) && !OTHER_THINGS.includes(`${file}: ${name}`))).toEqual([])
    // Each of the frame's is drawn by it: one that is not would weigh on every page for nothing.
    expect(FRAME_ICONS.filter((icon) => !named.some(({ name }) => name === icon))).toEqual([])
  })

  it('does hold the frame, so that the walk reaches it (a walk that finds nothing would pass)', () => {
    expect(loaded).toEqual(expect.arrayContaining(['app/router.tsx', 'i18n/index.tsx', 'entities/person/ui/Face.tsx']))
  })
})

describe('what the talk waits for before it is drawn', () => {
  it.each(['pages/talk/ui/TalkPage.tsx', 'pages/talk/ui/OpenConversation.tsx', 'widgets/talk-window/ui/TalkWindow.tsx'])('is none of the packages that the common parts are built on: %s', (entry) => {
    const loaded = [...firstLoad(join(SRC, entry))].filter((file) => /\.tsx?$/.test(file))
    const packages = new Set(loaded.flatMap((file) => packagesOf(readFileSync(file, 'utf8'))))
    expect([...packages].filter((name) => name.startsWith('@base-ui/') || ['cn', 'class-variance-authority'].includes(name))).toEqual([])
    expect([...packages]).toContain('react')
  })
})

describe('what the talk window holds', () => {
  it('is not the choice of a conversation, which is fetched once the window stands', () => {
    const files = [...firstLoad(join(SRC, 'widgets/talk-window/ui/TalkWindow.tsx'))].map((file) => relative(SRC, file))
    expect(files.filter((file) => file.startsWith('features/conversation-list/'))).toEqual([])
    // The walk reaches the conversation.
    expect(files).toContain('features/conversation/ui/ConversationPage.tsx')
  })

  it('is no reading of the org’s chart, which the talk page alone does', () => {
    const chart = join(SRC, 'api/lazyQueries/chart.ts')
    expect([...firstLoad(join(SRC, 'widgets/talk-window/ui/TalkWindow.tsx'))]).not.toContain(chart)
    expect([...firstLoad(join(SRC, 'pages/talk/ui/TalkPage.tsx'))]).toContain(chart)
  })

  it('is not the list to choose a conversation from, which comes when it is asked for', () => {
    const list = join(SRC, 'features/conversation-list/ui/AgentList.tsx')
    expect([...firstLoad(join(SRC, 'widgets/talk-window/ui/TalkWindow.tsx'))]).not.toContain(list)
    expect([...firstLoad(join(SRC, 'pages/talk/ui/TalkPage.tsx'))]).toContain(list)
  })

  it('is not the card beside a name, nor what the teams say of whom it is about: they come with the first name that is pointed at', () => {
    const loaded = [...firstLoad(join(SRC, 'widgets/talk-window/ui/TalkWindow.tsx'))].map((file) => relative(SRC, file))
    expect(loaded).toContain('shared/ui/hover-card.tsx')
    expect(loaded.filter((file) => /^(entities\/(presence|participant\/ui\/card)\/|shared\/ui\/hover-card-content)/.test(file))).toEqual([])
  })
})

describe('what the settings wait for before they are drawn', () => {
  it('is not the question before a device is removed, nor the words that only it says', () => {
    const loaded = [...firstLoad(join(SRC, 'pages/settings/ui/SettingsPage.tsx'))].map((file) => relative(SRC, file))
    const asked = ['pages/settings/ui/signers/RemoveConfirmation.tsx', 'pages/settings/ui/signers/QueuedDecisions.tsx', 'i18n/areas/deviceRemoval.ts', 'i18n/en/deviceRemoval.ts', 'i18n/ja/deviceRemoval.ts']
    expect(loaded.filter((file) => asked.includes(file))).toEqual([])
    // The walk reaches the row that the question is asked from, and the question brings its words.
    expect(loaded).toEqual(expect.arrayContaining(['pages/settings/ui/signers/RemoveDevice.tsx', 'i18n/areas/devicesPage.ts']))
    expect([...firstLoad(join(SRC, asked[0] ?? ''))].map((file) => relative(SRC, file))).toEqual(expect.arrayContaining(asked))
  })
})

describe('what a unit’s goal tab, its budget tab and the sheet of a new task wait for before they are drawn', () => {
  it.each(['goal/GoalTab.tsx', 'budget/BudgetTab.tsx', 'tasks/NewTaskSheet.tsx'])('is none of the packages that the common parts are built on: %s', (entry) => {
    const loaded = [...firstLoad(join(SRC, 'pages/org-chart/ui/tabs', entry))].filter((file) => /\.tsx?$/.test(file))
    const packages = new Set(loaded.flatMap((file) => packagesOf(readFileSync(file, 'utf8'))))
    expect([...packages].filter((name) => name.startsWith('@base-ui/') || ['cn', 'class-variance-authority'].includes(name))).toEqual([])
    expect([...packages]).toContain('react')
  })

  it('is not what only a press shows: the line that enters a number, the numbers entered, and the sheets of a target and of a budget', () => {
    const loaded = ['goal/GoalTab.tsx', 'budget/BudgetTab.tsx'].flatMap((entry) => [...firstLoad(join(SRC, 'pages/org-chart/ui/tabs', entry))]).map((file) => relative(join(SRC, 'pages/org-chart/ui/tabs'), file))
    expect(loaded.filter((file) => ['goal/KpiNumbers.tsx', 'goal/TargetSheet.tsx', 'budget/BudgetSheet.tsx', 'budget/OwnerBudgetActions.tsx'].includes(file))).toEqual([])
    // The walk reaches what each tab draws.
    expect(loaded).toEqual(expect.arrayContaining(['goal/GoalCard.tsx', 'budget/UnitWeekly.tsx']))
  })
})

describe('what the organization page waits for before it is drawn', () => {
  const loaded = [...firstLoad(join(SRC, 'pages/org-chart/ui/UnitsPage.tsx'))].map((file) => relative(SRC, file))

  it('is none of the packages that the common parts are built on: the tree and the head of the open page are drawn without them', () => {
    const packages = new Set(loaded.filter((file) => /\.tsx?$/.test(file)).flatMap((file) => packagesOf(readFileSync(join(SRC, file), 'utf8'))))
    expect([...packages].filter((name) => name.startsWith('@base-ui/') || ['cn', 'class-variance-authority'].includes(name))).toEqual([])
    expect([...packages]).toContain('react')
  })

  it('is not what only a press shows: the levels of a place, and the page of a seat', () => {
    expect(loaded.filter((file) => ['pages/org-chart/ui/place/PlaceLevels.tsx', 'pages/org-chart/ui/SeatPage.tsx'].includes(file))).toEqual([])
  })

  it('is not what only the owner of the node sees under the tree, which version each node holds, but its room', () => {
    expect(loaded.filter((file) => file.startsWith('pages/org-chart/ui/convergence/') && file.endsWith('.tsx'))).toEqual(['pages/org-chart/ui/convergence/ConvergenceShape.tsx'])
    expect(loaded).not.toContain('i18n/areas/convergence.ts')
  })

  it('is the tree and the page of a unit', () => {
    expect(loaded).toEqual(expect.arrayContaining(['pages/org-chart/ui/tree/UnitTree.tsx', 'pages/org-chart/ui/UnitPage.tsx']))
  })
})
