// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { readDecisionLog } from './decisionsAnswers'
import { readDeviceList } from './devicesAnswers'
import { readOrgDefinition } from './orgDefinitionAnswers'
import { readClaimState } from './claimAnswers'
import { readAbout, readMe } from './meAnswers'
import { readSession } from './sessionAnswers'
import { readPushSubscriptions, readPushTokens, readVapidKey } from './pushAnswers'
import { readTeamSnapshot } from './teamSnapshotAnswers'
import { readTokenUsage } from './usageAnswers'
import { ApiError, createApiClient } from './client'
import { budgetCalls } from './calls/budget'
import { claimCalls } from './calls/claim'
import { destinationCalls } from './calls/destinations'
import { usageCalls } from './calls/usage'
import { MalformedAnswer } from './malformedAnswer'

const fixture = (file: string): Record<string, any> => JSON.parse(readFileSync(resolve(process.cwd(), '..', 'testdata', file), 'utf8')) as Record<string, any>

/** The copy of a fixture with one thing changed by `change`, which is given the copy. */
const changed = (file: string, change: (copy: Record<string, any>) => void): unknown => {
  const copy = fixture(file)
  change(copy)
  return copy
}

const isRefused = (read: (raw: unknown) => unknown, raw: unknown): boolean => {
  try {
    read(raw)
    return false
  } catch (error) {
    if (error instanceof MalformedAnswer) return true
    throw error
  }
}

describe('what the node says of the account and of itself', () => {
  it.each(['me', 'me-member', 'me-funding', 'me-home-nodes', 'me-hides-titles', 'me-root-changes'])('takes the fixture %s, as it is', (name) => {
    const raw = fixture(`client/${name}.json`)
    expect(readMe(raw)).toBe(raw)
  })

  it('reads a guest from an older node without assuming support for request groups', () => {
    const guest = { member: 'guest', org: 'acme' }
    const viewer = readMe({ ...fixture('client/me-member.json'), guest })
    expect(viewer.guest).toEqual(guest)
    expect(viewer.supportsRequestGroups).toBeUndefined()
  })

  it('reads the optional request groups flag only as a boolean', () => {
    const reads = (value: unknown) => !isRefused(readMe, changed('client/me.json', (me) => (me.supportsRequestGroups = value)))
    expect(reads(true)).toBe(true)
    expect(reads(false)).toBe(true)
    expect(reads('true')).toBe(false)
    expect(reads(null)).toBe(false)
  })

  it('refuses a me without what the shell starts from, and one that has it as another type', () => {
    expect(isRefused(readMe, changed('client/me.json', (me) => delete me.orgs))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => delete me.account))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.account.label = 7)))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.orgs = {})))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.orgs[0].teams = null)))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.orgs[0].isRoot = 'yes')))).toBe(true)
    expect(isRefused(readMe, changed('client/me-funding.json', (me) => (me.funding[0].windows[0].utilization = '60%')))).toBe(true)
    expect(isRefused(readMe, changed('client/me-home-nodes.json', (me) => (me.homeNodes[0].url = null)))).toBe(true)
    expect(isRefused(readMe, changed('client/me-root-changes.json', (me) => (me.rootChanges = [{ what: 3 }, null, 'x'])))).toBe(false)
    expect(isRefused(readMe, null)).toBe(true)
    expect(isRefused(readMe, [])).toBe(true)
  })

  it('takes a guest in whatever shape the node says it, since the viewer must get a guest’s pages then', () => {
    for (const guest of [{ member: 'bob', org: 'acme' }, { member: 5 }, 'bob', [], 0]) expect(isRefused(readMe, changed('client/me.json', (me) => (me.guest = guest)))).toBe(false)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.guest = null)))).toBe(false)
  })

  it('takes a word of a closed set it does not know, and a field it does not know', () => {
    expect(isRefused(readMe, changed('client/me-root-changes.json', (me) => ((me.rootChanges[0].kind = 'aNewKind'), (me.aNewField = [1]))))).toBe(false)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.orgs[0].teams[0].location = 'elsewhere')))).toBe(false)
  })

  it('refuses an optional field that is there as null: the node leaves it out', () => {
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.hidesTitles = null)))).toBe(true)
    expect(isRefused(readMe, changed('client/me.json', (me) => (me.nodeId = null)))).toBe(true)
  })

  it('takes the about fixture and refuses one without its capabilities, or with a bad one', () => {
    expect(isRefused(readAbout, fixture('about.sample.json'))).toBe(false)
    expect(isRefused(readAbout, changed('about.sample.json', (about) => delete about.capabilities))).toBe(true)
    expect(isRefused(readAbout, changed('about.sample.json', (about) => (about.capabilities = 'a')))).toBe(true)
    expect(isRefused(readAbout, changed('about.sample.json', (about) => (about.capabilities = ['a', 1])))).toBe(true)
    expect(isRefused(readAbout, changed('about.sample.json', (about) => (about.signOut = 3)))).toBe(true)
    // What the page does not read is not asked for.
    expect(isRefused(readAbout, { capabilities: [] })).toBe(false)
  })

  it.each([65, 512, 513])('reads a node that lists %i capabilities', (count) => {
    const capabilities = Array.from({ length: count }, (_, n) => `c${n}`)
    expect(isRefused(readAbout, { capabilities })).toBe(false)
  })
})

describe('a team’s snapshot', () => {
  it.each(['client/team-snapshot-local.json', 'client/team-snapshot-replica.json', 'request-groups.json'])('takes the fixture %s', (file) => {
    expect(isRefused(readTeamSnapshot, fixture(file))).toBe(false)
  })

  it('refuses a snapshot whose view, lists or a request are not what the screens index into', () => {
    const file = 'client/team-snapshot-local.json'
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.view))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.view.requests = null)))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.view.people))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.view.people[0].status = 5)))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.view.people[0].holding = 'r-1')))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.view.requests[0].options))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.view.requests[0].answerWith = { kind: 'answer' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.mine = 'r-1')))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.source))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => (snapshot.source = { kind: 'replica' })))).toBe(true)
  })

  it('refuses a replica that does not say when it tried', () => {
    expect(isRefused(readTeamSnapshot, changed('client/team-snapshot-replica.json', (snapshot) => delete snapshot.source.triedAt))).toBe(true)
  })

  it('reads the ids of changed requests and refuses any other shape', () => {
    const reads = (ids: unknown) => !isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', (snapshot) => (snapshot.changed = ids)))
    expect(reads(['r-1'])).toBe(true)
    expect(reads([1])).toBe(false)
    expect(reads({})).toBe(false)
  })

  it('takes a snapshot with or without held requests, and refuses a hold in another form', () => {
    const file = 'client/team-snapshot-local.json'
    const withHeld = (held: unknown) => (snapshot: Record<string, any>): void => {
      snapshot.held = held
    }
    const at = '2026-01-02T00:00:00Z'
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.held))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': { at } })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': { at, until: at, claimedClient: 'web/1.0' } })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld(null)))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld([])))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': {} })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': { at, until: 5 } })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': { at, until: null } })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withHeld({ 'r-1': { at, claimedClient: 5 } })))).toBe(true)
  })

  it('takes a snapshot with or without requests in talk, and refuses one in another form', () => {
    const file = 'client/team-snapshot-local.json'
    const withTalk = (inTalk: unknown) => (snapshot: Record<string, any>): void => {
      snapshot.inTalk = inTalk
    }
    const repliedAt = '2026-01-02T00:00:00Z'
    expect(isRefused(readTeamSnapshot, changed(file, (snapshot) => delete snapshot.inTalk))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk({ 'r-1': { isUnread: false } })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk({ 'r-1': { repliedAt, isUnread: true } })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk(null)))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk([])))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk({ 'r-1': {} })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk({ 'r-1': { repliedAt, isUnread: 1 } })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withTalk({ 'r-1': { repliedAt: null, isUnread: true } })))).toBe(true)
  })

  it('refuses work, epics and what is waited on that are not what they should be', () => {
    const withWork = (snapshot: Record<string, any>): void => {
      snapshot.view.work = [{ ref: 'a#1', title: 'T', status: 'backlog', eta: { p50: 'x', p80: 'y', basis: 'z' } }]
    }
    expect(isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', withWork))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', (snapshot) => (snapshot.view.epics = [{ ref: 'a#1', title: 'E', total: 1, done: 0, doing: 0, remainingPoints: 1, blocked: [{ reason: 'external' }], basis: 'b' }])))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', (snapshot) => (snapshot.view.people[0].waitingOn = { kind: 'person' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', (snapshot) => (snapshot.view.people[0].waitingOn = { kind: 'lead' })))).toBe(false)
  })

  it('takes a work item’s chain of parents and its priorities, and refuses a parent without its title', () => {
    const withItem = (item: Record<string, unknown>) => (snapshot: Record<string, any>): void => {
      snapshot.view.work = [{ ref: 'a#3', title: 'T', status: 'inProgress', ...item }]
    }
    const file = 'client/team-snapshot-local.json'
    const chain = [{ ref: 'a#2', title: 'Parent' }, { ref: 'a#1', title: 'Top' }]
    expect(isRefused(readTeamSnapshot, changed(file, withItem({ parents: chain, effectivePriority: 'high' })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withItem({ parents: [{ ref: 'a#2' }] })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withItem({ parents: 'a#2' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withItem({ priority: 1 })))).toBe(true)
  })

  it('checks the parts of an explanation by their type and lets one of a type it does not know through', () => {
    const withPart = (part: unknown) => (snapshot: Record<string, any>): void => {
      snapshot.view.requests[0] = { ...fixture('request-explanation.sample.json'), answerWith: { kind: 'answer', target: 'r-1' }, explanation: { summary: 's', background: { about: 'a', whyNow: 'w', ifNobodyDecides: 'i' }, parts: [part] } }
    }
    const file = 'client/team-snapshot-local.json'
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'text', text: 't' })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'text' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'table', columns: ['a'], rows: ['b'] })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'bars', items: [{ label: 'a', value: '1' }] })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'checklist', items: [{ text: 'a' }] })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'delta', rows: [{ label: 'a', from: 'b' }] })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'mock', title: 't', html: 'h' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'caution' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'source' })))).toBe(true)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ type: 'a type of the future', body: 1 })))).toBe(false)
    expect(isRefused(readTeamSnapshot, changed(file, withPart({ title: 'no type' })))).toBe(true)
  })
})

describe('the decision log', () => {
  it.each(['client/decision-log.json', 'client/decision-log-member.json'])('takes the fixture %s', (file) => {
    expect(isRefused(readDecisionLog, fixture(file))).toBe(false)
  })

  it('refuses a log without its entries, an entry without its state, and a queued or refused state without what it carries', () => {
    expect(isRefused(readDecisionLog, {})).toBe(true)
    expect(isRefused(readDecisionLog, { entries: {} })).toBe(true)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => delete log.entries[0].state))).toBe(true)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => (log.entries[0].state = { kind: 'queued' })))).toBe(true)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => (log.entries[0].state = { kind: 'refused' })))).toBe(true)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => (log.entries[0].state = { kind: 'refused', message: 'no' })))).toBe(false)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => (log.entries[0].state = { kind: 'queued', attempts: 1, nextAt: 'x' })))).toBe(false)
    expect(isRefused(readDecisionLog, changed('client/decision-log.json', (log) => (log.entries[0].relayedFor = { id: 'a' })))).toBe(true)
  })
})

describe('the devices', () => {
  it.each(['client/device-list.json', 'client/device-list-p256.json'])('takes the fixture %s', (file) => {
    expect(isRefused(readDeviceList, fixture(file))).toBe(false)
  })

  it('keeps the kind of client of each device as the node names it, one of a newer node too', () => {
    expect(readDeviceList(fixture('client/device-list-p256.json')).clients).toEqual({ 'd-506ef1879d74': 'ios' })
    expect(readDeviceList(changed('client/device-list-p256.json', (list) => (list.clients = { 'd-506ef1879d74': 'watch' }))).clients).toEqual({ 'd-506ef1879d74': 'watch' })
    expect(readDeviceList(fixture('client/device-list.json'))).not.toHaveProperty('clients')
  })

  it('refuses a list whose orgs, devices or requests are not lists, a device or a request without what is shown of it', () => {
    expect(isRefused(readDeviceList, {})).toBe(true)
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => (list.orgs = null)))).toBe(true)
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => (list.orgs[0].devices = {})))).toBe(true)
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => delete list.orgs[0].devices[0].label))).toBe(true)
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => (list.requests = 'a')))).toBe(true)
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => (list.node = { url: 'u' })))).toBe(true)
  })

  it('takes how a request came as it is', () => {
    const request = fixture('client/device-request.json')
    const list = (via: unknown): unknown => ({ orgs: [], requests: [{ ...request, via }] })
    expect(isRefused(readDeviceList, list({ kind: 'access', email: 'a@b' }))).toBe(false)
    // The screen shows how a request came as the node wrote it, whatever it is.
    for (const via of [{ kind: 'access' }, { kind: 'oidc' }, { kind: 'local' }, { kind: 'another' }, 'x', 3]) expect(isRefused(readDeviceList, list(via))).toBe(false)
  })
})

describe('the refusal of an answer', () => {
  it('names what was read, as the screens that show the refusal say it', () => {
    const reads: Array<[(raw: unknown) => unknown, string]> = [
      [readMe, 'account'],
      [readAbout, 'node information'],
      [readTeamSnapshot, 'team view'],
      [readDecisionLog, 'decision log'],
      [readDeviceList, 'device list'],
      [readOrgDefinition, 'org definition'],
      [readClaimState, 'claim'],
      [readSession, 'session'],
      [readTokenUsage, 'token use'],
      [readPushSubscriptions, 'push subscriptions'],
      [readPushTokens, 'push tokens'],
      [readVapidKey, 'push key'],
    ]
    for (const [read, what] of reads) expect(() => read(null)).toThrow(`The node’s answer has a bad ${what}.`)
  })
})

describe('the parts inside a part of an answer', () => {
  it('checks the teams of an org, what is kept of recovery and the recovery key, in a me', () => {
    const refused = (change: (me: Record<string, any>) => void): boolean => isRefused(readMe, changed('client/me.json', change))
    expect(refused((me) => (me.orgs[0].teams = [{ id: 'app' }]))).toBe(true)
    expect(refused((me) => (me.orgs[0].recovery = { takesEffectAt: 3 }))).toBe(true)
    expect(refused((me) => (me.orgs[0].recoveryKey = { isSet: 'yes' }))).toBe(true)
    expect(refused((me) => (me.orgs[0].recoveryKey = { isSet: true, madeAt: 3 }))).toBe(true)
    expect(refused((me) => (me.orgs[0].recoveryKey = { isSet: true, madeAt: '2026-11-24T10:00:00Z' }))).toBe(false)
  })

  it('checks an option, a post, the background of an explanation and its terms, in a snapshot', () => {
    const refused = (change: (snapshot: Record<string, any>) => void): boolean => isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', change))
    const background = { about: 'a', whyNow: 'w', ifNobodyDecides: 'i' }
    const option = { key: 'a', text: 't', isRecommended: false }
    expect(refused((snapshot) => (snapshot.view.requests[0].options = [option]))).toBe(false)
    expect(refused((snapshot) => (snapshot.view.requests[0].options = [{ ...option, key: 5 }]))).toBe(true)
    expect(refused((snapshot) => (snapshot.view.requests[0].thread = [{ from: 'lead' }]))).toBe(true)
    expect(refused((snapshot) => (snapshot.view.requests[0].explanation = { summary: 's', background: { about: 1, whyNow: 'w', ifNobodyDecides: 'i' }, parts: [] }))).toBe(true)
    expect(refused((snapshot) => (snapshot.view.requests[0].explanation = { summary: 's', background: { ...background, terms: [{ term: 'a' }] }, parts: [] }))).toBe(true)
    expect(refused((snapshot) => (snapshot.view.requests[0].explanation = { summary: 's', background: { ...background, terms: [{ term: 'a', meaning: 'b' }] }, parts: [] }))).toBe(false)
  })

  it('checks what blocks a work item, the forecast of an epic and the parties, in a snapshot', () => {
    const refused = (change: (snapshot: Record<string, any>) => void): boolean => isRefused(readTeamSnapshot, changed('client/team-snapshot-local.json', change))
    const item = { ref: 'r', title: 't', status: 'todo' }
    const epic = { ref: 'e', title: 't', total: 1, done: 0, doing: 0, remainingPoints: 1, blocked: [], basis: 'b' }
    const withWork = (blocked: unknown) => (snapshot: Record<string, any>) => (snapshot.view.work = [{ ...item, blocked }])
    const withEpic = (forecast: unknown) => (snapshot: Record<string, any>) => (snapshot.view.epics = [{ ...epic, forecast }])
    expect(refused(withWork({ reason: 'waiting', since: '2026-11-24T10:00:00Z' }))).toBe(false)
    expect(refused(withWork({ since: '2026-11-24T10:00:00Z' }))).toBe(true)
    expect(refused(withWork({ reason: 'waiting', since: 3 }))).toBe(true)
    expect(refused(withEpic({ days: 3, at: '2026-11-24T10:00:00Z' }))).toBe(false)
    expect(refused(withEpic({ days: 'soon', at: '2026-11-24T10:00:00Z' }))).toBe(true)
    expect(refused(withEpic({ days: 3 }))).toBe(true)
    expect(refused((snapshot) => (snapshot.agentParties = [{ name: 'a' }]))).toBe(true)
    expect(refused((snapshot) => (snapshot.personParties = [{ id: 'p' }]))).toBe(true)
    expect(refused((snapshot) => (snapshot.agentParties = [{ name: 'a', id: 'x' }]))).toBe(false)
    expect(refused((snapshot) => (snapshot.ruleRequests = [7]))).toBe(true)
    expect(refused((snapshot) => (snapshot.ruleRequests = ['r-1']))).toBe(false)
  })

  it('checks a request to add a device', () => {
    expect(isRefused(readDeviceList, changed('client/device-list.json', (list) => (list.requests = [{ label: 'a phone' }])))).toBe(true)
  })
})

describe('the org’s definition', () => {
  it('takes the fixtures, with or without plans and KPIs, and a field it does not read', () => {
    for (const file of ['client/org.json', 'client/org-in-units.json']) expect(isRefused(readOrgDefinition, fixture(file))).toBe(false)
    expect(isRefused(readOrgDefinition, changed('client/org.json', (copy) => { delete copy.kpis; copy.later = { anything: true } }))).toBe(false)
    expect(isRefused(readOrgDefinition, { people: [], teams: [{ id: 'app' }] })).toBe(false)
  })

  it('refuses what the screens would index into: people, a person without an id, an account or a name, teams, a team without its id, a plan without what it holds, aims, KPIs, seats and external parties that are not lists', () => {
    const plan = { allocation: { build: 100 }, weeklyBudgetUsd: 100 }
    const refused = (definition: object): boolean => isRefused(readOrgDefinition, { people: [], ...definition })
    expect(isRefused(readOrgDefinition, { teams: [] })).toBe(true)
    expect(refused({ teams: [], people: {} })).toBe(true)
    const person = { id: 'owner', account: 'alice', label: 'Alice' }
    expect(refused({ teams: [], people: [person] })).toBe(false)
    for (const field of Object.keys(person)) expect(refused({ teams: [], people: [{ ...person, [field]: undefined }] }), field).toBe(true)
    expect(refused({})).toBe(true)
    expect(refused({ teams: {} })).toBe(true)
    expect(refused({ teams: [{ plan }] })).toBe(true)
    expect(refused({ teams: [{ id: 'app', plan: { allocation: {} } }] })).toBe(true)
    expect(refused({ teams: [{ id: 'app', plan: { ...plan, aims: 'none' } }] })).toBe(true)
    expect(refused({ teams: [{ id: 'app', plan: { ...plan, aims: [{ epic: 'e' }] } }] })).toBe(true)
    expect(refused({ teams: [], kpis: {} })).toBe(true)
    expect(refused({ teams: [], kpis: [{ label: 'no id' }] })).toBe(true)
    for (const listed of ['seats', 'externals']) {
      expect(refused({ teams: [], [listed]: [{ id: 's1', label: 'Dana' }] })).toBe(false)
      for (const wrong of [{}, [{ id: 's1' }], [{ label: 'Dana' }]]) expect(refused({ teams: [], [listed]: wrong }), listed).toBe(true)
    }
    expect(refused({ teams: [{ id: 'app', plan: null }] })).toBe(true)
  })
})

describe('where a claim stands, and the session', () => {
  const claim = { state: 'waiting', seat: 'Frontend', org: 'acme', pairingCode: '123456' }

  it('takes a claim that waits or is in, a state it does not know, and a field it does not know', () => {
    expect(isRefused(readClaimState, claim)).toBe(false)
    expect(isRefused(readClaimState, { ...claim, state: 'in' })).toBe(false)
    expect(isRefused(readClaimState, { ...claim, state: 'another', later: [1] })).toBe(false)
  })

  it('refuses a claim without what the page shows of it, or with it as another type', () => {
    for (const field of ['state', 'seat', 'org', 'pairingCode']) {
      expect(isRefused(readClaimState, { ...claim, [field]: undefined }), `${field} left out`).toBe(true)
      expect(isRefused(readClaimState, { ...claim, [field]: 3 }), `${field} as a number`).toBe(true)
    }
    for (const raw of [null, 'text', [], 0]) expect(isRefused(readClaimState, raw)).toBe(true)
  })

  it('takes a session with its write token, and refuses one without it', () => {
    expect(isRefused(readSession, { writeToken: 'abc', now: '2026-11-24T12:00:00Z' })).toBe(false)
    expect(isRefused(readSession, { writeToken: 'abc' })).toBe(false)
    for (const raw of [null, {}, { writeToken: 3 }, { now: 'x' }, []]) expect(isRefused(readSession, raw)).toBe(true)
  })
})

describe('the token use of a team', () => {
  it('takes the fixture and refuses what the costs page would index into', () => {
    expect(isRefused(readTokenUsage, fixture('client/usage.json'))).toBe(false)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => delete usage.byDay))).toBe(true)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => (usage.byDay[0].costUsd = [])))).toBe(true)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => (usage.byDay[0].costUsd = { a: '1' })))).toBe(true)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => delete usage.byPerson[0].tokens))).toBe(true)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => (usage.byPerson[0].tokens.cacheRead = null)))).toBe(true)
    expect(isRefused(readTokenUsage, changed('client/usage.json', (usage) => (usage.days = 'seven')))).toBe(true)
  })
})

describe('what the node keeps of its notices', () => {
  it('takes the fixtures and refuses a list that is not one, or an entry without what is shown of it', () => {
    expect(isRefused(readPushSubscriptions, fixture('client/push-subscription-list.json'))).toBe(false)
    expect(isRefused(readPushSubscriptions, {})).toBe(true)
    expect(isRefused(readPushSubscriptions, { subscriptions: null })).toBe(true)
    expect(isRefused(readPushSubscriptions, changed('client/push-subscription-list.json', (list) => (list.subscriptions[0].events = 'request')))).toBe(true)
    expect(isRefused(readPushSubscriptions, changed('client/push-subscription-list.json', (list) => delete list.subscriptions[0].endpoint))).toBe(true)
    expect(isRefused(readPushSubscriptions, changed('client/push-subscription-list.json', (list) => (list.subscriptions[0].lastFailure = { at: 'x' })))).toBe(true)
    expect(isRefused(readPushTokens, fixture('client/push-token-list.json'))).toBe(false)
    expect(isRefused(readPushTokens, {})).toBe(true)
    expect(isRefused(readPushTokens, changed('client/push-token-list.json', (list) => (list.tokens = {})))).toBe(true)
    expect(isRefused(readPushTokens, changed('client/push-token-list.json', (list) => (list.tokens[0].events = null)))).toBe(true)
    expect(isRefused(readPushTokens, changed('client/push-token-list.json', (list) => (list.tokens[0].guest = { member: 'a' })))).toBe(true)
    expect(isRefused(readVapidKey, fixture('client/push-vapid.json'))).toBe(false)
    expect(isRefused(readVapidKey, {})).toBe(true)
    expect(isRefused(readVapidKey, { publicKey: 1, keyId: 'a' })).toBe(true)
  })
})

describe('a call that is answered with what is not its answer', () => {
  const answering = (body: string) => createApiClient(() => Promise.resolve(new Response(body, { status: 200, headers: { 'content-type': 'application/json' } })))

  it.each([
    ['me', (api: ReturnType<typeof createApiClient>) => api.me()],
    ['about', (api: ReturnType<typeof createApiClient>) => api.about()],
    ['teamSnapshot', (api: ReturnType<typeof createApiClient>) => api.teamSnapshot('acme', 'app')],
    ['decisions', (api: ReturnType<typeof createApiClient>) => api.decisions(10)],
    ['devices', (api: ReturnType<typeof createApiClient>) => api.devices()],
    ['usage', (api: ReturnType<typeof createApiClient>) => api.calls(usageCalls).usage('acme', 'app', 7)],
    ['vapidKey', (api: ReturnType<typeof createApiClient>) => api.vapidKey()],
    ['pushSubscriptions', (api: ReturnType<typeof createApiClient>) => api.calls(destinationCalls).pushSubscriptions()],
    ['pushTokens', (api: ReturnType<typeof createApiClient>) => api.calls(destinationCalls).pushTokens()],
    ['budget', (api: ReturnType<typeof createApiClient>) => api.calls(budgetCalls).budget('acme', 'app')],
    ['orgDefinition', (api: ReturnType<typeof createApiClient>) => api.orgDefinition('acme')],
    ['claimState', (api: ReturnType<typeof createApiClient>) => api.calls(claimCalls).claimState()],
    ['redeemClaim', (api: ReturnType<typeof createApiClient>) => api.calls(claimCalls).redeemClaim({ code: 'c', publicKey: 'k', label: 'l', signature: 's' })],
  ])('%s fails as the node not answering, a 503, and not with an error of the reader', async (_name, call) => {
    for (const body of ['{}', '[]', 'null', '"text"', '7']) {
      const failure = await call(answering(body)).then(
        () => undefined,
        (error: unknown) => error,
      )
      expect(failure).toBeInstanceOf(ApiError)
      expect((failure as ApiError).status).toBe(503)
    }
  })

  it('asks for a claim by POST and gives the state it is answered with', async () => {
    const state = { state: 'waiting', seat: 'Frontend', org: 'acme', pairingCode: '123456' }
    const asked: string[] = []
    const api = createApiClient((request) => {
      asked.push(`${request.method} ${new URL(request.url, 'http://mock.local').pathname}`)
      return Promise.resolve(new Response(JSON.stringify(state), { status: 200, headers: { 'content-type': 'application/json' } }))
    })
    expect(await api.calls(claimCalls).redeemClaim({ code: 'c', publicKey: 'k', label: 'l', signature: 's' })).toEqual(state)
    expect(await api.calls(claimCalls).claimState()).toEqual(state)
    expect(asked).toEqual(['POST /api/claim', 'GET /api/claim'])
  })

  it('gives the answer as it came when it is one', async () => {
    const raw = fixture('client/me.json')
    expect(await answering(JSON.stringify(raw)).me()).toEqual(raw)
  })
})
