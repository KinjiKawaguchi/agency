import { isId } from '../shared/idForm'
import type { OrgPermissions, PermissionAction, PermissionGroup, PermissionGroupId, PermissionLine, PermissionRule, PermissionUnit, Subject } from './calls/orgPermissions'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>
const record = (v: unknown): v is Raw => typeof v === 'object' && v !== null && !Array.isArray(v)
const id = (v: unknown): v is string => typeof v === 'string' && isId(v)
const ids = (v: unknown): boolean => Array.isArray(v) && v.every(id) && new Set(v).size === v.length
const count = (v: unknown): v is number => typeof v === 'number' && Number.isSafeInteger(v) && v >= 0
const time = (v: unknown): v is string => typeof v === 'string' && /^\d{4}-\d\d-\d\dT/.test(v) && Number.isFinite(Date.parse(v))
const groups = ['see', 'work', 'change', 'org'] as const
const actions: Record<PermissionGroupId, readonly PermissionAction[]> = {
  see: ['readRequests', 'readTeam', 'readTickets', 'readUsage'],
  work: ['answerRequest', 'answerFor', 'messageAgent', 'setStatus', 'prioritize', 'assign', 'sendRequest', 'messageOtherAgent', 'moveTicket'],
  change: ['inviteMember', 'signUnitVersion', 'editSubtree', 'editWithinReach', 'removeWithinReach', 'armUnitChange', 'setWeeklyBudget', 'exceedBudgetLimit', 'changeDelegatedUnit'],
  org: ['addKpi', 'changeKpi', 'removeKpi', 'setFirstRecoveryKey', 'removeDelegation', 'approveHeldUnit', 'approveHeldKpi'],
}
const rules: readonly PermissionRule[] = [
  'addressee', 'relay', 'member', 'teamOwner', 'agentKey', 'unitDelegation', 'memberDevice', 'rootNode', 'personUnitKey', 'agentUnitKey',
  'unitSuspended', 'pendingRecovery', 'delegationExpired', 'requestLimit', 'markLimit', 'removalLimit', 'arming', 'budgetLimit',
  'kpiLimit', 'kpiInUse', 'recoveryKeyExists', 'terminalOnly',
]

function unit(v: unknown): v is PermissionUnit {
  if (!record(v) || !id(v.unit) || !ids(v.agents)) return false
  if (v.kind === 'person') return ids(v.departments) && ids(v.teams) && count(v.unitQuota) && count(v.agentQuota)
  return v.kind === 'agent' && typeof v.wholeSubtree === 'boolean' && ids(v.units)
    && ids(v.removableAgents) && ids(v.removableSeats) && (v.until === null || time(v.until))
    && [v.additionalAgents, v.additionalUnits, v.retirementSlots, v.weeklyBudgetTotalUsd, v.weeklyBudgetLimitUsd, v.weeklyBudgetCeilingUsd].every(count)
    && [v.perHour, v.perDay, v.removalsPerVersion, v.removalsPerHour].every((limit) => limit === null || count(limit))
}

/** Unknown scope fields can narrow a right. Skip the line rather than showing a broader scope. */
function known(line: unknown, group: PermissionGroupId, org: string, units: ReadonlySet<string>): line is PermissionLine {
  if (!record(line) || !record(line.scope)) return false
  if (!actions[group].some((a) => a === line.action) || !rules.some((r) => r === line.rule)) return false
  if (line.level !== 'can' && line.level !== 'cannot' && line.level !== 'needsApproval') return false
  const scope = line.scope
  const fields = Object.keys(scope)
  if (group === 'org') {
    if (line.action === 'removeDelegation') return fields.length === 2 && id(scope.unit) && ids(scope.alsoRemoves)
    if (line.action === 'changeKpi' || line.action === 'removeKpi') return fields.length === 2 && scope.org === org && id(scope.kpi)
    return fields.length === 1 && scope.org === org
  }
  if (group === 'see' || group === 'work') {
    if (line.action === 'answerFor' && scope.party === undefined) return false
    if (line.action === 'messageAgent' && scope.custody === undefined) return false
    return id(scope.team) && fields.every((field) => ['team', 'party', 'custody'].includes(field))
      && (scope.party === undefined || id(scope.party))
      && (scope.custody === undefined || scope.custody === 'hardware' || scope.custody === 'browser' || scope.custody === 'file')
  }
  if (line.action === 'inviteMember') return fields.length === 1 && scope.org === org
  if (!id(scope.unit) || (line.action !== 'signUnitVersion' && !units.has(scope.unit))) return false
  if (line.action !== 'removeWithinReach') return fields.length === 1
  return fields.length === 3 && count(scope.minimum) && count(scope.maximum) && scope.minimum > 0 && scope.minimum <= scope.maximum
}

function groupOf(raw: unknown, group: PermissionGroupId, subject: Subject): PermissionGroup {
  if (!record(raw) || raw.id !== group || !Array.isArray(raw.lines)) throw new MalformedAnswer('permission group')
  const units = raw.units === undefined ? [] : raw.units
  if (!Array.isArray(units) || !units.every(unit) || units.some((one) => one.kind !== subject.kind || group !== 'change')) {
    throw new MalformedAnswer('permission units')
  }
  const names = new Set(units.map((one) => one.unit))
  if (names.size !== units.length) throw new MalformedAnswer('repeated delegation')
  const lines = raw.lines.filter((line): line is PermissionLine => known(line, group, subject.org, names))
  return { id: group, lines, ...(units.length === 0 ? {} : { units }) }
}

export function readPermissions(value: unknown, subject: Subject): OrgPermissions {
  if (!record(value) || !time(value.asOf) || value.org !== subject.org || value.id !== subject.id || value.kind !== subject.kind
    || !count(value.version) || value.version !== subject.version) throw new MalformedAnswer('permission subject or version')
  const entries = value.groups
  if (!Array.isArray(entries) || entries.length !== groups.length) throw new MalformedAnswer('permission groups')
  const { org, version, kind, id } = subject
  return { org, version, kind, id, asOf: value.asOf, groups: groups.map((group, index) => groupOf(entries[index], group, subject)) }
}
