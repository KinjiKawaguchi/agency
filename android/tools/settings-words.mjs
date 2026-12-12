// The settings screen uses the web's words for its groups, its way back and the one line each row says of itself.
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
for (const language of ['en', 'ja']) {
  const { settingsScreen: words } = await import(new URL(`../../web/src/i18n/${language}/settingsScreen.ts`, import.meta.url))
  const { members } = await import(new URL(`../../web/src/i18n/${language}/members.ts`, import.meta.url))
  const { history } = await import(new URL(`../../web/src/i18n/${language}/history.ts`, import.meta.url))
  const { time } = await import(new URL(`../../web/src/i18n/${language}/shell.ts`, import.meta.url))
  const { notices } = await import(new URL(`../../web/src/i18n/${language}/notices.ts`, import.meta.url))
  const { settingsPlugins: plugins } = await import(new URL(`../../web/src/i18n/${language}/settingsPlugins.ts`, import.meta.url))
  const { inbox } = await import(new URL(`../../web/src/i18n/${language}/inbox.ts`, import.meta.url))
  const { devicesPage } = await import(new URL(`../../web/src/i18n/${language}/devicesPage.ts`, import.meta.url))
  const remove = devicesPage.remove
  // The web's word for this browser is 「この端末」 on Android (xweg, the owner's answer); the rest of the sentence is the web's.
  const thisDevice = text => language === 'ja' ? text.replaceAll('このブラウザ', 'この端末') : text.replaceAll('this browser', 'this device')
  // What the owner agreed in the pictures of the removal (t945, lhja) and of the node's speed row (xweg) and the web does not say: Japanese as drawn. The English is a plain rendering of the
  // same sentences, until the owner says it.
  const native = language === 'ja' ? {
    'devices.thisDevice': 'この端末',
    'devices.remove.joinTwo': ' と ',
    'devices.remove.joinMany': '、',
    'devices.remove.authCount': 'この端末の認証（指紋か顔）が、組織ごとに 1 回あります。{orgs} で、{count} 回です。',
    'devices.remove.waitingFor': '{orgs} の分は、署名を待っています。もう一度「外す」を押すと、続けます。',
    'devices.remove.authTitle': 'ブラウザやアプリを外します',
    'devices.remove.authSubtitle': '{org}({position} / {total})',
    'devices.remove.authDescription': '{label}(照合コード {code})を外します。二度と署名できません。',
    'devices.requests.title': '追加の申し出',
    'devices.requests.lead': '新しいブラウザやアプリを追加したいという申し出は、インボックスに届きます。',
    'devices.requests.open': 'インボックスで確かめる',
  } : {
    'devices.thisDevice': 'this device',
    'devices.remove.joinTwo': ' and ',
    'devices.remove.joinMany': ', ',
    'devices.remove.authCount': 'This device asks for your fingerprint or face once for each org: {orgs}, {count} in all.',
    'devices.remove.waitingFor': 'The removal from {orgs} waits for your signature. Press Remove again to go on.',
    'devices.remove.authTitle': 'Removing a browser or app',
    'devices.remove.authSubtitle': '{org} ({position} / {total})',
    'devices.remove.authDescription': '{label} (pairing code {code}) is removed. It can never sign again.',
    'devices.requests.title': 'Requests to add',
    'devices.requests.lead': 'A request to add a new browser or app reaches your inbox.',
    'devices.requests.open': 'Check in the inbox',
  }
  const { rootChanges } = await import(new URL(`../../web/src/i18n/${language}/rootChanges.ts`, import.meta.url))
  const expected = {
    back: words.back,
    ...Object.fromEntries(['security', 'connections', 'org', 'notices', 'input', 'look'].map(key => [`groups.${key}`, words.groups[key]])),
    'about.voice': words.about.voice,
    'about.node': words.about.node,
    'rows.browsers': words.rows.browsers,
    'about.browsers': words.about.browsers,
    'values.count': words.values.count('{count}'),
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
    'members.roles.member': members.roles.member,
    'members.roles.answerer': members.roles.answerer,
    'members.hosted': members.hosted,
    'members.hostedSignIn.set': members.hostedSignIn.set,
    'members.hostedSignIn.unset': members.hostedSignIn.unset,
    'members.noDevices': members.noDevices,
    'members.device': members.device('{label}', '{kind}', '{added}'),
    'members.keyKinds.ed25519': members.keyKinds.ed25519,
    'members.keyKinds.p256': members.keyKinds.p256,
    'members.department': members.department('{id}'),
    'members.seats': members.seats,
    'members.noSeats': members.noSeats,
    'members.externals': members.externals,
    'members.noExternals': members.noExternals,
    'members.askAbout': members.askAbout('{topics}'),
    'members.noTopics': members.noTopics,
    'members.answeredBy': members.answeredBy('{names}'),
    'members.ownerAnswers': members.ownerAnswers,
    'rows.history': words.rows.history,
    'about.history': words.about.history,
    'history.version': history.version('{number}'),
    'history.signed': history.signed('{when}'),
    'history.signedBy': history.signedBy('{key}'),
    'history.signatures.valid': history.signatures.valid,
    'history.signatures.invalid': history.signatures.invalid,
    'history.signatures.notChecked': history.signatures.notChecked,
    'history.notKept': history.notKept,
    'history.fork': history.fork,
    'history.comparedWith': history.comparedWith('{number}'),
    'history.noChanges': history.noChanges,
    'history.empty': history.empty,
    'history.more': history.more,
    'history.loadingMore': history.loadingMore,
    'history.retry': history.retry,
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
    'members.held': members.held,
    'members.heldLead': members.heldLead,
    'members.noneHeld': members.noneHeld,
    'members.heldAt': members.heldAt('{what}', '{when}'),
    // The list of the browsers and apps and their removal (agency#3635 row 10, the owner's answers to t945, lhja and xweg): the web's words, with 「この端末」 (xweg) where the web says this browser.
    // Counts are said exactly or as a floor ("以上"), which the web's sentence chooses by a flag: each is made both ways.
    'devices.addedOn': devicesPage.addedOn('{when}'),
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
    'devices.remove.signedBy.exact': remove.signedBy('{count}', false, '{label}'),
    'devices.remove.signedBy.atLeast': remove.signedBy('{count}', true, '{label}'),
    'devices.remove.notRecordedBy.exact': remove.notRecordedBy('{count}', false, '{label}'),
    'devices.remove.notRecordedBy.atLeast': remove.notRecordedBy('{count}', true, '{label}'),
    'devices.remove.queuedOther.exact': remove.queuedOther('{count}', false, '{label}'),
    'devices.remove.queuedOther.atLeast': remove.queuedOther('{count}', true, '{label}'),
    ...native,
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
