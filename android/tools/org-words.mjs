// The tree pane uses the web's approved org words; no native wording fork. Only what the web has no screen for is written here (`native`).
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
  const { app, time, loading } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { unitState: state } = await import(new URL(`../../web/src/i18n/${language}/unitState.ts`, import.meta.url))
  const { unitTasks: tasks } = await import(new URL(`../../web/src/i18n/${language}/unitTasks.ts`, import.meta.url))
  const { projectProgress: progress } = await import(new URL(`../../web/src/i18n/${language}/projectProgress.ts`, import.meta.url))
  const { convergence } = await import(new URL(`../../web/src/i18n/${language}/convergence.ts`, import.meta.url))
  const { durationUnits } = await import(new URL(`../../web/src/i18n/${language}/durationUnits.ts`, import.meta.url))
  const { unitBudget: budget } = await import(new URL(`../../web/src/i18n/${language}/unitBudget.ts`, import.meta.url))
  const { unitGoal: goal } = await import(new URL(`../../web/src/i18n/${language}/unitGoal.ts`, import.meta.url))
  const { unitResults: results } = await import(new URL(`../../web/src/i18n/${language}/unitResults.ts`, import.meta.url))
  const { outcomes } = await import(new URL(`../../web/src/i18n/${language}/outcomes.ts`, import.meta.url))
  const { funding } = await import(new URL(`../../web/src/i18n/${language}/funding.ts`, import.meta.url))
  const { costs } = await import(new URL(`../../web/src/i18n/${language}/costs.ts`, import.meta.url))
  const { unitPerson: person } = await import(new URL(`../../web/src/i18n/${language}/unitPerson.ts`, import.meta.url))
  const { whoCard: card } = await import(new URL(`../../web/src/i18n/${language}/whoCard.ts`, import.meta.url))
  const { unitPlugins: plugins } = await import(new URL(`../../web/src/i18n/${language}/unitPlugins.ts`, import.meta.url))
  const { unitTargetEditor: editor } = await import(new URL(`../../web/src/i18n/${language}/unitTargetEditor.ts`, import.meta.url))
  const { teamTalk } = await import(new URL(`../../web/src/i18n/${language}/teamTalk.ts`, import.meta.url))
  // The line of the rules a panel keeps is the web's own function of a list of labels: its text before the first, between two, and after the last, found with marks and checked on lists of one and three.
  const [first, second] = ['\u0001', '\u0002']
  const rulesLine = plugins.panel.rules([first, second])
  const rulesPrefix = rulesLine.slice(0, rulesLine.indexOf(first))
  const rulesSeparator = rulesLine.slice(rulesLine.indexOf(first) + 1, rulesLine.indexOf(second))
  const rulesSuffix = rulesLine.slice(rulesLine.indexOf(second) + 1)
  assert.equal(plugins.panel.rules(['x']), `${rulesPrefix}x${rulesSuffix}`)
  assert.equal(plugins.panel.rules(['x', 'y', 'z']), `${rulesPrefix}x${rulesSeparator}y${rulesSeparator}z${rulesSuffix}`)
  // A word with a count is given twice, for 1 (`.one`) and for any other count (`.many`), as `moreAbove` is: the app picks by the count.
  const counted = (key, word) => ({ [`${key}.one`]: word(1), [`${key}.many`]: word('{count}') })
  // Words the web has no screen for, after the approved mock and the Apple apps: the limits of a plugin's rules, a notice and a request for a
  // broken one, the targets of the units below, an org with no KPI and adding one, and a unit with no target.
  const native = language === 'ja' ? {
    'plugins.settings.onBroken': '決まりを守れていないとき',
    'plugins.settings.notify': '通知する',
    'plugins.settings.request': 'インボックスにリクエストを出す',
    'plugins.settings.requestNote': 'リクエストはエージェントのチームのビューに入り、そのチームのエージェントと、そのビューを読むノードが見ます。見えるのは、組織のチームが決まりを守れていないことといつからかだけで、どの決まりかと数字は見えません。',
    'plugins.limits.unit.count': '件数', 'plugins.limits.unit.percent': '割合', 'plugins.limits.unit.seconds': '時間', 'plugins.limits.unit.ratio': '比',
    'plugins.limits.side.atMost': '以下なら守れています', 'plugins.limits.side.atLeast': '以上なら守れています',
    'plugins.limits.suffix.count': '件', 'plugins.limits.suffix.percent': '%',
    'plugins.limits.standing': '既定 {value}',
    'plugins.limits.note': '空にすると決まりを外します（既定のある決まりは既定に戻ります）。',
    'plugins.limits.problems.notANumber': '0 以上の数を入れてください。',
    'plugins.limits.problems.notWhole': '件数は整数で入れてください。',
    'plugins.limits.problems.outOfRange': '大きすぎるか、小数点以下が長すぎます。',
    'goal.below.title': '下のチームの目標', 'goal.below.none': 'なし', 'goal.below.count.one': '1 件', 'goal.below.count.many': '{count} 件',
    'results.noTarget.title': 'このチームには、まだ目標がありません',
    'results.noTarget.text': '「目標」で、このチームの目標を決めると、その KPI の数字が、ここに出ます。',
    'goal.noKpi.title': '目標は、組織で共有する KPI ごとに決めます',
    'goal.noKpi.text': 'この組織には、KPI がまだありません。KPI（何を測るか）は組織全体で共有し、目標（いつまでに、いくつにするか）はチームごとに決めます。',
    'goal.kpi.add': '組織の KPI を足す',
    'goal.kpi.sheetTitle': 'KPI を足す',
    'goal.kpi.name': '名前',
    'goal.kpi.unit': '単位',
    'goal.kpi.units.percent': '%',
    'goal.kpi.units.count': '件',
    'goal.kpi.units.usd': 'ドル',
    'goal.kpi.units.seconds': '秒',
    'goal.kpi.direction': 'よい向き',
    'goal.kpi.higher': '高いほどよい',
    'goal.kpi.lower': '低いほどよい',
    'goal.kpi.waiting': 'KPI「{label}」を足す変更が、組織の鍵の署名を待っています。',
    'goal.kpi.notAdded': 'KPI は追加されませんでした。',
    // What stands beside the tree on a wide screen while no unit is open; the web draws the tree alone there.
    'page.choose': 'チームを選んでください。',
  } : {
    'page.choose': 'Choose a unit.',
    'plugins.settings.onBroken': 'When a rule is not kept',
    'plugins.settings.notify': 'Notify me',
    'plugins.settings.request': 'File a request in the inbox',
    'plugins.settings.requestNote': "The request goes into the team's view, which the team's agents and every node that reads the team see. It says only that the unit did not keep a rule and since when, never which rule or a figure.",
    'plugins.limits.unit.count': 'Count', 'plugins.limits.unit.percent': 'Percentage', 'plugins.limits.unit.seconds': 'Duration', 'plugins.limits.unit.ratio': 'Ratio',
    'plugins.limits.side.atMost': 'kept at or below the limit', 'plugins.limits.side.atLeast': 'kept at or above the limit',
    'plugins.limits.suffix.count': '', 'plugins.limits.suffix.percent': '%',
    'plugins.limits.standing': 'Default: {value}',
    'plugins.limits.note': 'An empty field sets no limit of yours (a rule with a default goes back to it).',
    'plugins.limits.problems.notANumber': 'Enter a number, 0 or more.',
    'plugins.limits.problems.notWhole': 'Enter a whole number for a count.',
    'plugins.limits.problems.outOfRange': 'The number is too large, or has too many decimal places.',
    'goal.below.title': 'Targets of the units below', 'goal.below.none': 'None', 'goal.below.count.one': '1 target', 'goal.below.count.many': '{count} targets',
    'results.noTarget.title': 'This unit has no target yet',
    'results.noTarget.text': 'Set a target for this unit under Targets, and the numbers of its KPI show here.',
    'goal.noKpi.title': 'A target is set for each KPI the org shares',
    'goal.noKpi.text': 'This org has no KPI yet. A KPI (what is measured) is shared by the whole org, and a target (which value, by when) is set for each unit.',
    'goal.kpi.add': 'Add an org KPI',
    'goal.kpi.sheetTitle': 'Add a KPI',
    'goal.kpi.name': 'Name',
    'goal.kpi.unit': 'Unit',
    'goal.kpi.units.percent': '%',
    'goal.kpi.units.count': 'Count',
    'goal.kpi.units.usd': 'US dollars',
    'goal.kpi.units.seconds': 'Seconds',
    'goal.kpi.direction': 'Which way is better',
    'goal.kpi.higher': 'Higher',
    'goal.kpi.lower': 'Lower',
    'goal.kpi.waiting': 'Adding the KPI “{label}” waits for the root key\'s signature.',
    'goal.kpi.notAdded': 'The KPI was not added.',
  }
  const expected = {
    'page.tabs.tasks': words.page.tabs.tasks, 'page.tabs.budget': words.page.tabs.budget, 'page.tabs.goal': words.page.tabs.goal, 'page.tabs.results': words.page.tabs.results,
    ...Object.fromEntries(['title', 'scope', 'empty.title', 'empty.text', 'noNumber'].map(key => [`results.${key}`, lookup(results, key)])),
    ...Object.fromEntries(['higher', 'lower', 'noNumbers', 'chartNoData', 'listed'].map(key => [`outcomes.${key}`, outcomes[key]])),
    ...Object.fromEntries(['rose', 'fell', 'unchanged', 'better', 'worse'].map(key => [`outcomes.movement.${key}`, outcomes.movement[key]])),
    'outcomes.lastNumber': outcomes.lastNumber('{value}', '{date}'), 'outcomes.lastNumberIn': outcomes.lastNumberIn('{date}'),
    'outcomes.trend': outcomes.trend('{label}'), 'outcomes.movement.from': outcomes.movement.from('{word}', '{change}', '{base}', '{date}', '{size}'),
    'outcomes.movement.same': outcomes.movement.same('{base}', '{date}'),
    ...Object.fromEntries(['open', 'close', 'day', 'value', 'save', 'saving', 'full', 'forbidden'].map(key => [`outcomes.enter.${key}`, outcomes.enter[key]])),
    'outcomes.enter.saved': outcomes.enter.saved('{value}', '{date}'), 'outcomes.enter.problems.date': outcomes.enter.problems.date, 'outcomes.enter.problems.value': outcomes.enter.problems.value,
    ...Object.fromEntries(['show', 'hide', 'title', 'empty', 'replaced'].map(key => [`outcomes.history.${key}`, outcomes.history[key]])),
    ...Object.fromEntries(['title', 'scope', 'empty.title', 'empty.text', 'noTarget', 'aboutAbove', 'wholeOrg', 'numbersUnread'].map(key => [`goal.${key}`, lookup(goal, key)])),
    ...Object.fromEntries(['title', 'orgSaysNothing', 'hardwareOnly', 'browsersToo', 'letBrowsers', 'onlyHardware', 'browserCaution', 'waitingBrowsers', 'waitingHardware', 'notChanged', 'busy']
      .map(key => [`teamTalk.${key}`, teamTalk[key]])),
    'goal.target': goal.target('{value}', '{date}'), 'goal.above': goal.above('{unit}', '{value}', '{date}'),
    ...Object.fromEntries(['setTarget', 'editTarget', 'kpiInput', 'valueInput', 'dayInput', 'valueForm', 'valueTrailingZero', 'dayInvalid', 'requestChange', 'cancelChange',
      'removeTarget', 'valueDuration', 'durationHint', 'waitingUnknown', 'staysUnset', 'inInbox', 'notChanged'].map(key => [`goal.edit.${key}`, editor[key]])),
    'goal.edit.sheetTitle': editor.sheetTitle('{unit}'), 'goal.edit.waitingSetting': editor.waitingSetting('{kpi}', '{value}', '{date}'),
    'goal.edit.waitingRemoving': editor.waitingRemoving('{kpi}'), 'goal.edit.stays': editor.stays('{value}'),
    ...Object.fromEntries(['weekly', 'allocation', 'notSet', 'allocationEmpty', 'allocationUncapped', 'overAllocation', 'overSpend', 'noBudget',
      'noSpend', 'partial', 'breakdown', 'breakdownHint', 'self', 'couldNotRead'].map(key => [`budget.${key}`, budget[key]])),
    ...Object.fromEntries(['unitCapPercent', 'givenTotal', 'cap', 'capPercent', 'spentTotal', 'remaining', 'beyond', 'total']
      .map(key => [`budget.${key}`, budget[key]('{amount}')])),
    ...Object.fromEntries(['subscriptions', 'allowance', 'thisNode', 'home', 'readableLess', 'unreadable', 'notShared', 'notSupported', 'notShown',
      'noSubscriptions', 'unavailable'].map(key => [`budget.${key}`, budget[key]])),
    'budget.threshold': budget.threshold('{percent}'), 'budget.usageLabel': budget.usageLabel('{percent}'),
    'budget.thresholdLabel': budget.thresholdLabel('{used}', '{threshold}'), 'budget.cannotShare': budget.cannotShare('{release}'),
    ...Object.fromEntries(['reachesThresholdTitle', 'limitTitle', 'expectedTitle', 'noPace', 'noPaceTitle', 'sameTitle'].map(key => [`funding.${key}`, funding[key]])),
    'funding.reachesThreshold': funding.reachesThreshold('{percent}', '{time}'), 'funding.expected': funding.expected('{percent}'),
    'funding.over': funding.over('{percent}'), 'funding.resets': funding.resets('{when}'), 'funding.resetsIn': funding.resetsIn('{when}', '{left}'),
    'funding.same': funding.same('{source}', '{node}'),
    ...Object.fromEntries(['add', 'title', 'submit', 'cancel', 'failed', 'detach', 'detachFailed'].map(key => [`plugins.attach.${key}`, plugins.attach[key]])),
    'plugins.attach.scope': plugins.attach.scope('{unit}'), 'plugins.attach.taken': plugins.attach.taken('{name}'),
    ...Object.fromEntries(['open', 'title', 'interval', 'mark', 'save', 'failed'].map(key => [`plugins.settings.${key}`, plugins.settings[key]])),
    ...Object.fromEntries(['alreadyAttached', 'changed', 'notKnown', 'notRead'].map(key => [`plugins.write.${key}`, plugins.write[key]])),
    'app.write.unreachable': app.unreachable, 'app.write.couldNotAnswer': app.couldNotAnswer, 'app.write.forbidden': app.writeForbidden, 'app.write.gone': app.writeGone,
    'app.write.tooLarge': app.writeTooLarge, 'app.write.busy': app.writeBusy, 'app.write.notAccepted': app.writeNotAccepted, 'app.write.refused': app.writeRefused('{reason}'),
    'app.write.failure': app.writeFailure('{head}', '{tail}'), 'app.write.signInExpired': app.signInExpired.message,
    ...Object.fromEntries(['title', 'scope'].map(key => [`plugins.rules.${key}`, plugins.rules[key]])),
    ...Object.fromEntries(['atMost', 'atLeast'].flatMap(kind => [[`plugins.rules.limit.${kind}`, plugins.rules.limit[kind]('{value}')], [`plugins.rules.noLimit.${kind}`, plugins.rules.noLimit[kind]]])),
    ...Object.fromEntries(['kept', 'broken', 'off', 'unknown'].map(key => [`plugins.rules.states.${key}`, plugins.rules.states[key]])),
    'plugins.rules.now': plugins.rules.now('{value}'),
    'plugins.rules.beyond.label': plugins.rules.beyond.label, 'plugins.rules.beyond.separator': plugins.rules.beyond.separator,
    ...counted('plugins.rules.beyond.count', count => plugins.rules.beyond.count(count)),
    ...Object.fromEntries(['count', 'percent', 'seconds', 'ratio'].map(key => [`plugins.rules.value.${key}`, plugins.rules.value[key]('{value}')])),
    'plugins.mark.title': words.brokenRule.title, 'plugins.mark.label': words.brokenRule.label,
    'plugins.kind': plugins.panel.kind, 'plugins.unread': plugins.panel.unread, 'plugins.from': plugins.from('{unit}'),
    ...Object.fromEntries(['nothingToCount', 'countedElsewhere', 'noTeamOrRepository', 'sharedRepository']
      .map(key => [`plugins.uncounted.${key}`, plugins.panel.uncounted[key]])),
    'plugins.rules.prefix': rulesPrefix, 'plugins.rules.separator': rulesSeparator, 'plugins.rules.suffix': rulesSuffix,
    ...Object.fromEntries(['seconds', 'minutes', 'hours', 'days'].flatMap(unit => Object.entries(counted(`plugins.every.${unit}`, count => plugins.panel.every[unit](count))))),
    'person.back': words.personHeader.back('{unit}'), 'person.notFound.title': person.notFound.title, 'person.notFound.text': person.notFound.text,
    'person.kinds.agent': words.personHeader.kinds.agent, 'person.kinds.person': words.personHeader.kinds.person,
    ...Object.fromEntries(['title', 'decides', 'signs', 'reads', 'orgChanges', 'none', 'holdsNoKey', 'ownTeam', 'addressedToThem', 'rootKeyHere']
      .map(key => [`person.permissions.${key}`, person.permissions[key]])),
    'person.permissions.line': person.permissions.line('{label}', '{value}'),
    'person.where.title': person.where.title,
    // What one is in a unit, which the web says on the card of a name and in the branch of a member's page.
    ...Object.fromEntries(['main', 'also', 'head'].map(key => [`person.where.${key}`, card[key]])),
    ...Object.fromEntries(['title', 'titleYou', 'live', 'unreadable', 'human', 'teamFailed'].map(key => [`person.now.${key}`, person.now[key]])),
    ...Object.fromEntries(['title', 'empty', 'noTeam'].map(key => [`person.recent.${key}`, person.recent[key]])),
    'person.recent.unread': person.recent.unread(['{teams}']),
    ...Object.fromEntries(['title', 'empty', 'noProject', 'unnamed', 'unnamedMember'].map(key => [`person.held.${key}`, person.held[key]])),
    'person.held.unread': person.held.unread(['{teams}']),
    ...Object.fromEntries(['title', 'none', 'inbox'].map(key => [`person.waiting.${key}`, person.now.waiting[key]])),
    ...counted('person.waiting.some', count => person.now.waiting.some(count, ['{teams}'])),
    'person.waiting.team': person.now.waiting.team('{team}', '{count}'),
    'person.waiting.partial': person.now.waiting.partial(['{teams}']),
    'person.waiting.teamsUnread': person.now.waiting.teamsUnread(['{teams}']),
    ...counted('person.held.backlog', count => person.held.backlog(count, '{team}')),
    'costs.kind.subscription': costs.kinds.subscription, 'costs.kind.apiKey': costs.kinds.apiKey,
    'costs.window.sevenDay': costs.windows.sevenDay, 'costs.window.fiveHour': costs.windows.fiveHour,
    'costs.unknownUsage': costs.unknownUsage, 'costs.stale': costs.stale('{window}'),
    'budget.since': budget.since('{date}'), 'budget.differentWeeks': budget.differentWeeks('{names}'), 'budget.unread': budget.unread('{names}'),
    'budget.allocationWithin': budget.allocationWithin('{cap}', '{given}', '{rest}'), 'budget.allocationOver': budget.allocationOver('{cap}', '{given}'),
    'budget.overAllocationDetail': budget.overAllocationDetail('{given}', '{cap}'), 'budget.spentAgainst': budget.spentAgainst('{cap}', '{spent}'),
    'budget.overSpendDetail': budget.overSpendDetail('{cap}', '{spent}'), 'budget.share': budget.share('{amount}', '{total}'),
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
    'time.unknown': time.unknown, 'time.justNow': time.justNow,
    ...Object.fromEntries(['title', 'what', 'loading', 'thisNode', 'late', 'team.notSaid', 'team.notStarted', 'team.notConfigured']
      .map(key => [`convergence.${key}`, lookup(convergence, key)])),
    ...Object.fromEntries(Object.entries(convergence.reasons).map(([key, value]) => [`convergence.reasons.${key}`, value])),
    'convergence.newest': convergence.newest('{version}'), 'convergence.newestSince': convergence.newestSince('{version}', '{when}'),
    'convergence.upToDate': convergence.upToDate('{version}'), 'convergence.behind': convergence.behind('{version}', '{newest}'),
    'convergence.tookAt': convergence.tookAt('{when}'), 'convergence.notOffered': convergence.notOffered('{release}'),
    'convergence.team.applied': convergence.team.applied('{version}'),
    'convergence.failed': loading.failed(convergence.what, '{tail}'), 'convergence.tryAgain': loading.tryAgain,
    ...Object.fromEntries(['label', 'windows.lastHour', 'rampTo', 'failed', 'reload', 'teamUnread', 'cut', 'clear']
      .map(key => [`progress.${key}`, lookup(progress, key)])),
    ...counted('progress.projects', count => progress.projects(count)),
    'progress.windows.between': progress.windows.between('{from}', '{to}'),
    ...Object.fromEntries(['one', 'many'].flatMap(tasks => ['one', 'many'].map(projects => [`progress.pickedDone.${tasks}.${projects}`,
      progress.pickedDone('{window}', tasks === 'one' ? 1 : '{tasks}', projects === 'one' ? 1 : '{projects}')]))),
    ...counted('progress.pickedStalled', count => progress.pickedStalled(count, '{hours}')),
    'progress.rampFrom': progress.rampFrom('{hours}'), 'progress.lastMove': progress.lastMove('{duration}'),
    'progress.noMove': progress.noMove('{hours}'), 'progress.stalled': progress.stalled('{hours}'),
    'progress.waiting': progress.waiting('{count}'),
    'progress.tasksCaption': progress.tasksCaption('{done}', '{total}'), 'progress.tasksOf': progress.tasksOf('{title}', '{done}', '{total}', '{day}'),
    'progress.doneOf': progress.doneOf('{title}', '{done}', '{total}'),
    ...counted('progress.doneSegment', count => progress.doneSegment('{window}', count)),
    ...counted('progress.doneBefore', count => progress.doneBefore(count)),
    ...Object.fromEntries(Object.entries(durationUnits).map(([key, value]) => [`duration.${key}`, value])),
    ...Object.fromEntries(['page.back', 'page.notFound.title', 'page.notFound.text', 'page.tabs.state']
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
    notJoined: words.notJoined, seatLabel: words.seatLabel('{name}'),
    readFailed: app.pageLoad.failed, retry: inbox.failed.retry,
    ...native,
  }
  assert(Object.values(expected).every(value => typeof value === 'string'))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/org_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected)
  console.log(`${language}: ${Object.keys(expected).length} organization words match`)
}
