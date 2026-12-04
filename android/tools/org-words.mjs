// The tree pane uses the web's approved org words; no native wording fork.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
// Web catalogs use extensionless TypeScript imports; resolve them without changing the web's module boundary.
registerHooks({ resolve(specifier, context, next) {
  if (specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier) && context.parentURL?.includes('/web/src/i18n/')) {
    return next(`${specifier}.ts`, context)
  }
  return next(specifier, context)
} })
const lookup = (root, path) => path.split('.').reduce((value, key) => value[key], root)
for (const language of ['en', 'ja']) {
  const { orgUnits: words } = await import(new URL(`../../web/src/i18n/${language}/orgUnits.ts`, import.meta.url))
  const { app, time } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { unitState: state } = await import(new URL(`../../web/src/i18n/${language}/unitState.ts`, import.meta.url))
  const { unitTasks: tasks } = await import(new URL(`../../web/src/i18n/${language}/unitTasks.ts`, import.meta.url))
  const { unitBudget: budget } = await import(new URL(`../../web/src/i18n/${language}/unitBudget.ts`, import.meta.url))
  const budgetArgs = {
    unitCap: ['amount'], unitCapPercent: ['amount'], givenTotal: ['amount'],
    allocationWithin: ['cap', 'given', 'rest'], allocationOver: ['cap', 'given'], overAllocationDetail: ['given', 'cap'],
    cap: ['amount'], capPercent: ['amount'], spentTotal: ['amount'], spentAgainst: ['cap', 'spent'],
    remaining: ['amount'], beyond: ['amount'], overSpendDetail: ['cap', 'spent'], since: ['date'],
    differentWeeks: ['names'], unread: ['names'], total: ['amount'], share: ['amount', 'total'],
    threshold: ['percent'], usageLabel: ['percent'], thresholdLabel: ['used', 'threshold'], reset: ['time'], sameAs: ['source', 'node'],
  }
  const { unitGoal: goal } = await import(new URL(`../../web/src/i18n/${language}/unitGoal.ts`, import.meta.url))
  const { unitResults: results } = await import(new URL(`../../web/src/i18n/${language}/unitResults.ts`, import.meta.url))
  const { outcomes } = await import(new URL(`../../web/src/i18n/${language}/outcomes.ts`, import.meta.url))
  const { durationUnits: duration } = await import(new URL(`../../web/src/i18n/${language}/durationUnits.ts`, import.meta.url))
  const expected = {
    'page.tabs.goal': words.page.tabs.goal,
    ...Object.fromEntries(['title', 'scope', 'empty.title', 'empty.text', 'noTarget', 'aboutAbove', 'wholeOrg', 'numbersUnread']
      .map(key => [`goal.${key}`, lookup(goal, key)])),
    'goal.target': goal.target('{value}', '{date}'), 'goal.above': goal.above('{unit}', '{value}', '{date}'),
    'page.tabs.results': words.page.tabs.results, 'results.title': results.title, 'results.scope': results.scope, 'results.empty.title': results.empty.title, 'results.empty.text': results.empty.text, 'results.noNumber': results.noNumber, 'outcomes.noNumbers': outcomes.noNumbers, 'outcomes.lastNumber': outcomes.lastNumber('{value}', '{date}'),
    'outcomes.lastNumberIn': outcomes.lastNumberIn('{date}'), 'outcomes.trend': outcomes.trend('{label}'),
    'outcomes.listed': outcomes.listed, 'outcomes.chartNoData': outcomes.chartNoData,
    ...Object.fromEntries(Object.entries(duration).map(([key, value]) => [`duration.${key}`, value])),
    'page.tabs.budget': words.page.tabs.budget,
    ...Object.fromEntries(Object.entries(budget).map(([key, value]) => [`budget.${key}`,
      typeof value === 'function' ? value(...budgetArgs[key].map(name => `{${name}}`)) : value])),
    'page.tabs.tasks': words.page.tabs.tasks,
    ...Object.fromEntries(['loading', 'switchLabel', 'filters.label', 'filters.priority', 'filters.assignee', 'filters.project', 'filters.unassigned', 'filters.noProject', 'filters.remove', 'empty.title', 'empty.text', 'noTeam.title', 'noTeam.text', 'noMatch.text', 'noMatch.remove', 'teamsMissing', 'row.unassigned', 'projectHeads.project', 'projectHeads.owner', 'projectHeads.done']
      .map(key => [`tasks.${key}`, lookup(tasks, key)])),
    ...Object.fromEntries(Object.entries(tasks.states).map(([key, value]) => [`tasks.states.${key}`, value])),
    ...Object.fromEntries(Object.entries(tasks.priorities).map(([key, value]) => [`tasks.priorities.${key}`, value])),
    'tasks.tasks': tasks.tasks('{count}'), 'tasks.projects': tasks.projects('{count}'),
    'tasks.group.fold': tasks.group.fold('{state}', '{count}'), 'tasks.group.more': tasks.group.more('{count}'),
    'tasks.priorityOf': tasks.priorityOf('{name}'), 'tasks.row.team': tasks.row.team('{name}'),
    'tasks.row.pullRequest': tasks.row.pullRequest('{number}'),
    'tasks.progress': tasks.progress('{done}', '{total}'), 'tasks.progressOf': tasks.progressOf('{title}'),
    'tasks.missing': tasks.missing('{team}'), 'tasks.notNamed': tasks.notNamed('{team}'),
    'time.unknown': time.unknown,
    ...Object.fromEntries(['page.back', 'page.choose', 'page.notFound.title', 'page.notFound.text', 'page.tabs.state']
      .map(key => [key, lookup(words, key)])),
    'page.head': words.page.head('{name}'), 'page.tabsLabel': words.page.tabsLabel('{name}'),
    ...Object.fromEntries(['title', 'live', 'agents.title', 'agents.none', 'agents.unreadable', 'flow.title', 'flow.empty', 'flow.messageTo']
      .map(key => [`state.${key}`, lookup(state, key)])),
    ...Object.fromEntries(Object.entries(state.status).map(([key, value]) => [`state.status.${key}`, value])),
    'state.agents.since': state.agents.since('{time}'),
    'state.flow.unread': state.flow.unread(['{teams}']),
    'state.flow.from': state.flow.from('{from}', '{to}'),
    'state.flow.added': state.flow.added('{ref}'),
    'state.flow.addedFor': state.flow.addedFor('{ref}', '{who}'),
    'state.flow.changed': state.flow.changed('{ref}', '{from}', '{to}'),
    'state.flow.opened': state.flow.opened('{ref}'),
    'state.flow.merged': state.flow.merged('{ref}'),
    ...Object.fromEntries(['treeLabel', 'above', 'loading', 'empty.title', 'empty.text', 'oldNode.title', 'oldNode.text']
      .map(key => [key, lookup(words, key)])),
    fold: words.fold('{name}'), unfold: words.unfold('{name}'), level: words.level('{count}'),
    showMore: words.showMore('{shown}', '{rest}'),
    'moreAbove.one': words.moreAbove(1), 'moreAbove.many': words.moreAbove('{count}'),
    readFailed: app.pageLoad.failed, retry: inbox.failed.retry,
  }
  assert(Object.values(expected).every(value => typeof value === 'string'))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/org_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected)
  console.log(`${language}: ${Object.keys(expected).length} organization words match`)
}
