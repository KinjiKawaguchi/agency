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
  }
  assert(Object.values(expected).every(value => typeof value === 'string' && value !== ''))
  const path = new URL(`../inbox/src/main/resources/agency/inbox/settings_${language}.json`, import.meta.url)
  if (process.argv.includes('--write')) await writeFile(path, JSON.stringify(expected, null, 2) + '\n')
  else assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), expected, `${language}: review and run settings-words.mjs --write`)
  console.log(`${language}: ${Object.keys(expected).length} settings words match`)
}
