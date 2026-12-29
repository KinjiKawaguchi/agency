// The settings screen uses the web's words for its groups, its way back and the one line each row says of itself.
import { readFile, writeFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { ownWords } from './settings-own.mjs'
// Web catalogs use extensionless TypeScript imports; resolve them without changing the web's module boundary.
registerHooks({ resolve(specifier, context, next) {
  if (specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier) && context.parentURL?.includes('/web/src/i18n/')) {
    return next(`${specifier}.ts`, context)
  }
  return next(specifier, context)
} })
for (const language of ['en', 'ja']) {
  const { settingsScreen: words } = await import(new URL(`../../web/src/i18n/${language}/settingsScreen.ts`, import.meta.url))
  const { members } = await import(new URL(`../../web/src/i18n/${language}/members.ts`, import.meta.url))
  const { history } = await import(new URL(`../../web/src/i18n/${language}/history.ts`, import.meta.url))
  const { time, app } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { notices } = await import(new URL(`../../web/src/i18n/${language}/notices.ts`, import.meta.url))
  const { settingsPlugins: plugins } = await import(new URL(`../../web/src/i18n/${language}/settingsPlugins.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { devicesPage } = await import(new URL(`../../web/src/i18n/${language}/devicesPage.ts`, import.meta.url))
  const { deviceRemoval } = await import(new URL(`../../web/src/i18n/${language}/deviceRemoval.ts`, import.meta.url))
  const remove = { ...devicesPage.remove, ...deviceRemoval }
  // The web's word for this browser is 「この端末」 on Android (xweg, the owner's answer); the rest of the sentence is the web's.
  const thisDevice = text => language === 'ja' ? text.replaceAll('このブラウザ', 'この端末') : text.replaceAll('this browser', 'this device')
  // What the owner agreed in the pictures of the removal (t945, lhja) and of the node's speed row (xweg) and the web does not say: Japanese as drawn. The English is a plain rendering of the
  // same sentences, until the owner says it.
  const native = language === 'ja' ? {
    'devices.thisDevice': 'この端末',
    'devices.remove.joinTwo': ' と ',
    'devices.remove.joinMany': '、',
    'devices.remove.authCount': 'この端末の認証（指紋か顔）が、組織ごとに 1 回あります。{orgs} で、{count} 回です。',
    'devices.remove.waitingFor': '{orgs} の分は、署名を待っています。もう一度「登録を解除」を押すと、続けます。',
    'devices.remove.authTitle': 'ブラウザやアプリの登録を解除します',
    'devices.remove.authSubtitle': '{org}({position} / {total})',
    'devices.remove.authDescription': '{label}(照合コード {code})の登録を解除します。二度と署名できません。',
    // The home node row's way out: the words of the question it opens (「ホームノードを変更しますか？」), since the app has no sign-out to end and a word that promised one would mislead.
    'node.changeHome': 'ホームノードを変更',
    'devices.requests.title': '登録の申し出',
    'devices.requests.lead': '新しいブラウザやアプリを登録したいという申し出は、インボックスに届きます。',
    'devices.requests.open': 'インボックスで確かめる',
    // The inbox's pairing card says this while a request waits (pairing_waiting); the web's sentence adds that the screen switches by itself, which the settings do not do.
    'devices.lacking.waiting': 'このアプリの承認を待っています',
    // The notices this app makes on its own (agency#5261): the web has no such switches. The kinds are the iPhone's words, and the lead approved the rest.
    'rows.appNotices': 'このアプリの通知',
    'about.appNotices': 'アプリを閉じているときも通知します。',
    'appNotices.request': 'リクエストがあなたを待っているとき',
    'appNotices.reply': 'エージェントが返信したとき',
    'appNotices.device': 'ブラウザやアプリが登録を待っているとき',
    'appNotices.heldChange': '署名の申し出があったとき',
    // As the owner's mock of the settings draws the kind (settings-v9, agency#5300).
    'appNotices.teamNode': 'チームのノードが 24 時間応答しないとき、また応答したとき',
    'appNotices.systemOff': 'Android の設定で通知がオフです。オンにするまで、アプリを閉じているときは知らせられません。',
    'appNotices.openSettings': '設定を開く',
    // The always-connected mode (agency#5262).
    // The agents and the accounts that only run teams on the members row and its page (agency#5347): the iPhone's words.
    'values.peopleAndAgents': '人 {people}、エージェント {agents}',
    'members.agents': 'エージェント',
    'members.agentsCount': '{count} 体',
    'members.agentsPointer': '組織の画面で見る',
    'members.unitsUnread': 'チームを読み込めませんでした。',
    'members.nodes': 'ノード',
    'members.runsTeamsOnly': 'チームを動かすだけ',
    'appNotices.always': '常時接続',
    'appNotices.alwaysAbout': 'オンの間、ホームノードを約 30 秒ごとに確かめて、早く知らせます。電池を多く使います。端末が眠っている間や、端末がこの接続を止めたときは、遅れます。オンの間は、端末がロックされていても確かめます。',
  } : {
    'devices.thisDevice': 'this device',
    'devices.remove.joinTwo': ' and ',
    'devices.remove.joinMany': ', ',
    'devices.remove.authCount': 'This device asks for your fingerprint or face once for each org: {orgs}, {count} in all.',
    'devices.remove.waitingFor': 'The removal from {orgs} waits for your signature. Press Remove again to go on.',
    'devices.remove.authTitle': 'Removing a browser or app',
    'devices.remove.authSubtitle': '{org} ({position} / {total})',
    'devices.remove.authDescription': '{label} (pairing code {code}) is removed. It can never sign again.',
    'node.changeHome': 'Change home node',
    'devices.requests.title': 'Requests to add',
    'devices.requests.lead': 'A request to add a new browser or app reaches your inbox.',
    'devices.requests.open': 'Check in the inbox',
    'devices.lacking.waiting': 'Waiting for device approval',
    'values.peopleAndAgents': 'People {people}, agents {agents}',
    'members.agents': 'Agents',
    'members.agentsCount': 'Agents: {count}',
    'members.agentsPointer': 'See in Organization',
    'members.unitsUnread': 'Could not load the units.',
    'members.nodes': 'Nodes',
    'members.runsTeamsOnly': 'Runs teams only',
    'rows.appNotices': 'Notifications of this app',
    'about.appNotices': 'Notifies you also while the app is closed.',
    'appNotices.request': 'When a request is waiting for you',
    'appNotices.reply': 'When an AI agent replies',
    'appNotices.device': 'When a browser or app is waiting to be added',
    'appNotices.heldChange': 'When a signature is asked for',
    'appNotices.teamNode': 'When a team’s node does not answer for 24 hours, and when it answers again',
    'appNotices.systemOff': 'Notifications are off in Android settings. Until you turn them on, the app cannot tell you anything while it is closed.',
    'appNotices.openSettings': 'Open settings',
    'appNotices.always': 'Always connected',
    'appNotices.alwaysAbout': 'While on, the app checks your home node about every 30 seconds and tells you sooner. It uses more battery. It is slower while the device is asleep or when the device stops this connection. While on, it checks also while the device is locked.',
  }
  const { metrics } = await import(new URL(`../../web/src/i18n/${language}/metrics.ts`, import.meta.url))
  // The node's speed row: the web's words for what the node measured; the row's own line is the first half of the web's (the owner's answer to xweg: Android measures nothing of its own).
  const speedAbout = language === 'ja' ? 'ノードが測った速さです。' : 'The speeds the node measured.'
  const { rootChanges } = await import(new URL(`../../web/src/i18n/${language}/rootChanges.ts`, import.meta.url))
  const expected = {
    back: words.back,
    ...Object.fromEntries(['security', 'connections', 'org', 'notices', 'input', 'look'].map(key => [`groups.${key}`, words.groups[key]])),
    'about.voice': words.about.voice,
    'about.node': words.about.node,
    'rows.browsers': words.rows.browsers,
    'about.browsers': words.about.browsers,
    'values.count': words.values.count('{count}'),
    'rows.account': words.rows.account,
    'rows.node': words.rows.node,
    'values.unreadable': words.values.unreadable,
    'values.connected': words.values.connected,
    'node.address': words.node.address,
    'node.version': words.node.version,
    'node.state': words.node.state,
    'rows.members': words.rows.members,
    'about.members': words.about.members,
    'values.people': words.values.people('{count}'),
    'failed.title': words.failed.title,
    'failed.retry': words.failed.retry,
    'time.justNow': time.justNow,
    'members.org': members.org,
    'members.heading': members.members,
    'members.none': members.noMembers,
    'members.hosted': members.hosted,
    'members.device': members.device('{label}', '{kind}', '{added}'),
    'members.keyKinds.ed25519': members.keyKinds.ed25519,
    'members.keyKinds.p256': members.keyKinds.p256,
    'members.department': members.department('{id}'),
    'members.askAbout': members.askAbout('{topics}'),
    'members.noTopics': members.noTopics,
    'members.answeredBy': members.answeredBy('{names}'),
    'members.ownerAnswers': members.ownerAnswers,
    // The claim link and the waiting claims (agency#5552): the web's words.
    ...Object.fromEntries(['code', 'reject', 'failed', 'unread', 'onMac'].map(key => [`members.claims.${key}`, members.claims[key]])),
    ...Object.fromEntries(['make', 'email', 'copy', 'failed', 'emailInvalid', 'localOnly'].map(key => [`members.link.${key}`, members.link[key]])),
    'rows.history': words.rows.history,
    'history.signedBy': history.signedBy('{key}'),
    'history.noChanges': history.noChanges,
    'about.notices': words.about.notices,
    'rows.plugins': words.rows.plugins,
    'about.plugins': words.about.plugins,
    'values.pluginsOn': words.values.pluginsOn('{count}'),
    'plugins.on': plugins.on,
    'plugins.available': plugins.available,
    'plugins.noneOn': plugins.noneOn,
    'plugins.attachedTo': plugins.attachedTo,
    'plugins.keys': plugins.keys,
    'plugins.key.set': plugins.key('{name}', true),
    'plugins.key.notSet': plugins.key('{name}', false),
    'plugins.keysUnreadable': plugins.keysUnreadable,
    'plugins.separator': plugins.separator,
    'plugins.turnOn': plugins.turnOn('{name}'),
    'plugins.turnOff': plugins.turnOff('{name}'),
    'plugins.turningOn': plugins.turningOn,
    'plugins.turningOff': plugins.turningOff,
    'plugins.switchFailed.refused': plugins.switchFailed.refused,
    'plugins.switchFailed.unreachable': plugins.switchFailed.unreachable,
    'plugins.switchFailed.couldNotAnswer': plugins.switchFailed.couldNotAnswer,
    'plugins.attachHint': plugins.attachHint,
    'notices.title': notices.destinations.title,
    'notices.none': notices.destinations.none,
    'notices.kinds.browser': notices.destinations.kinds.browser,
    'notices.kinds.app': notices.destinations.kinds.app,
    'notices.registered': notices.destinations.registered('{when}'),
    // The node's refusals of an address, in the web's words.
    'members.link.emailIsOwner': app.writeRefusal.claimEmailIsOwner,
    'members.link.emailIsGuest': app.writeRefusal.claimEmailIsGuest,
    'members.held': members.held,
    'members.heldAt': members.heldAt('{what}', '{when}'),
    // The list of the browsers and apps and their removal (agency#3635 row 10, the owner's answers to t945, lhja and xweg): the web's words, with 「この端末」 (xweg) where the web says this browser.
    // Counts are said exactly or as a floor ("以上"), which the web's sentence chooses by a flag: each is made both ways.
    'devices.addedOn': devicesPage.addedOn('{when}'),
    // The orgs that do not hold this app's key while others do (agency#2478): the web's words, with 「この端末」 for this browser. The button is the web's "add this device".
    'devices.lacking.title': devicesPage.lacking.title,
    'devices.lacking.lead': thisDevice(devicesPage.lacking.lead('{orgs}')),
    'devices.lacking.ask': thisDevice(devicesPage.ask),
    'devices.lacking.code': thisDevice(devicesPage.codeLabel),
    'devices.remove.button': remove.button,
    'devices.remove.buttonFor': remove.buttonFor('{label}'),
    'devices.remove.title': remove.title('{label}'),
    'devices.remove.body': remove.body('{label}', '{code}'),
    'devices.remove.fromOrgs': remove.fromOrgs('{orgs}'),
    'devices.remove.cancel': remove.cancel,
    'devices.remove.removing': remove.removing,
    'devices.remove.removed': remove.removed('{label}'),
    'devices.remove.removedFrom': remove.removedFrom('{label}', '{orgs}'),
    'devices.remove.stillIn': thisDevice(remove.stillIn('{orgs}')),
    'devices.remove.last': remove.last('{label}', '{orgs}'),
    'devices.remove.failed': remove.failed,
    'devices.remove.pendingRoot': `${remove.pendingRoot[0]}agency root-sign${remove.pendingRoot[1]}`,
    'devices.remove.handedOn': remove.handedOn,
    'devices.remove.notKnown': remove.notKnown,
    'devices.remove.signedBy.exact': remove.signedBy('{count}', false, '{label}'),
    'devices.remove.signedBy.atLeast': remove.signedBy('{count}', true, '{label}'),
    'devices.remove.notRecordedBy.exact': remove.notRecordedBy('{count}', false, '{label}'),
    'devices.remove.notRecordedBy.atLeast': remove.notRecordedBy('{count}', true, '{label}'),
    'devices.remove.queuedOther.exact': remove.queuedOther('{count}', false, '{label}'),
    'devices.remove.queuedOther.atLeast': remove.queuedOther('{count}', true, '{label}'),
    ...native,
    ...ownWords[language],
    // The recovery key row: the owner's words, the same as the web's.
    'rows.recoveryKey': words.rows.recoveryKey,
    'about.recoveryKey': words.about.recoveryKey,
    'values.keyMade': words.values.keyMade,
    'values.keyNotMade': words.values.keyNotMade,
    'values.keyNotKnown': words.values.keyNotKnown,
    'recoveryKey.made': words.recoveryKey.made('{org}'),
    'recoveryKey.madeOn': words.recoveryKey.madeOn('{org}', '{date}'),
    'recoveryKey.notMade': words.recoveryKey.notMade('{org}'),
    'recoveryKey.notKnown': words.recoveryKey.notKnown('{org}'),
    'recoveryKey.toMake': words.recoveryKey.toMake,
    'recoveryKey.toReplace': words.recoveryKey.toReplace,
    'recoveryKey.words': words.recoveryKey.words,
    // The row of the confirmation before a decision, and its screen: the web's words, with the check box's own words quoted exactly in the hint (agency#3635, item F).
    'rows.confirm': words.rows.confirm,
    'about.confirm': words.about.confirm,
    'confirm.on': inbox.settings.on,
    'confirm.off': inbox.settings.off,
    'confirm.label': inbox.settings.label,
    'confirm.onNote': inbox.settings.onNote,
    'confirm.offNote': inbox.settings.offNote,
    'confirm.hint': inbox.settings.hint,
    // The node's speed row.
    'rows.speed': words.rows.speed,
    'about.speed': speedAbout,
    'values.notMeasured': words.values.notMeasured,
    'speed.bounds': metrics.bounds,
    'speed.period': metrics.period,
    'speed.daysOne': metrics.days(1),
    'speed.days': metrics.days('{count}'),
    'speed.unavailable': metrics.unavailable,
    'speed.couldNotAnswer': metrics.couldNotAnswer,
    'speed.none': metrics.none,
    'speed.atMost': metrics.atMost('{value}'),
    'speed.slowerThan': metrics.slowerThan('{value}'),
    'speed.ms': metrics.ms('{count}'),
    'speed.seconds': metrics.seconds('{count}'),
    'speed.budget.title': metrics.budget.title,
    'speed.budget.lead': metrics.budget.lead('{bound}'),
    'speed.budget.noReads': metrics.budget.noReads,
    'speed.budget.within': metrics.budget.within('{bound}'),
    'speed.budget.over': metrics.budget.over('{bound}'),
    'speed.budget.undetermined': metrics.budget.undetermined('{bound}', '{budget}'),
    'speed.budget.requests': metrics.budget.requests('{count}'),
    'speed.budget.overRoutes': metrics.budget.overRoutes,
    'speed.groups.title': metrics.groups.title,
    'speed.groups.group': metrics.groups.group,
    'speed.groups.requests': metrics.groups.requests,
    'speed.groups.errors': metrics.groups.errors,
    'speed.groups.inNodeRead': metrics.groups.inNodeRead,
    ...Object.fromEntries(Object.entries(metrics.groups.names).map(([name, text]) => [`speed.groups.names.${name}`, text])),
    'speed.objectives.title': metrics.objectives.title,
    'speed.objectives.lead': metrics.objectives.lead,
    'speed.objectives.target': metrics.objectives.target('{group}', '{bound}'),
    'speed.objectives.measured': metrics.objectives.measured('{value}'),
    ...Object.fromEntries(Object.entries(metrics.objectives.states).map(([state, text]) => [`speed.objectives.states.${state}`, text])),
    // The held changes of the members list, worded from their kind and fields as the inbox words them (agency#3829); the kinds beyond the first four are Japanese only, as the web's.
    'root.addMember': rootChanges.addMember('{label}', '{member}'),
    'root.addDevice': rootChanges.addDevice('{label}', '{member}'),
    'root.removeDevice': rootChanges.removeDevice('{device}', '{member}'),
    'root.renameDevice': rootChanges.renameDevice('{device}', '{label}', '{member}'),
    ...(rootChanges.held === undefined ? {} : {
      'root.claimSeat': rootChanges.held.claimSeat('{seat}', '{label}'),
      'root.setAim': rootChanges.held.setAim('{team}', '{epic}', '{kpi}'),
      'root.changeAim': rootChanges.held.changeAim('{team}', '{epic}', '{from}', '{to}'),
      'root.clearAim': rootChanges.held.clearAim('{team}', '{epic}', '{kpi}'),
      'root.setTarget': rootChanges.held.setTarget('{unit}', '{kpi}', '{value}', '{by}'),
      'root.changeTarget': rootChanges.held.changeTarget('{unit}', '{kpi}', '{currentValue}', '{currentBy}', '{value}', '{by}'),
      'root.clearTarget': rootChanges.held.clearTarget('{unit}', '{kpi}'),
      'root.setUnitBudget': rootChanges.held.setUnitBudget('{unit}', '{usd}'),
      'root.changeUnitBudget': rootChanges.held.changeUnitBudget('{unit}', '{from}', '{to}'),
      'root.clearUnitBudget': rootChanges.held.clearUnitBudget('{unit}', '{usd}'),
      'root.addKpi': rootChanges.held.addKpi('{kpi}', '{unit}', '{better}'),
      ...Object.fromEntries(Object.entries(rootChanges.held.kpiUnits).map(([unit, word]) => [`root.kpiUnit.${unit}`, word])),
      ...Object.fromEntries(Object.entries(rootChanges.held.kpiBetter).map(([way, word]) => [`root.kpiBetter.${way}`, word])),
      'root.talkWithBrowsers': rootChanges.held.talkWithBrowsers('{team}'),
      'root.talkWithHardwareOnly': rootChanges.held.talkWithHardwareOnly('{team}'),
      'root.unitChange': rootChanges.held.unitChange('{agent}', '{unit}', '{changes}'),
    }),
  }
  assert(Object.values(expected).every(value => typeof value === 'string' && value !== ''))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/settings_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${language}: review and run settings-words.mjs --write`)
  console.log(`${language}: ${Object.keys(expected).length} settings words match`)
}
