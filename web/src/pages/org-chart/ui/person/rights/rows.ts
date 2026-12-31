import type { PermissionGroup, PermissionLine, PermissionUnit } from '@/api/calls/orgPermissions'
import type { Messages } from '@/i18n/en'
import type { Labels } from './labels'

type Words = Messages['orgPermissions']
interface Row {
  name: string
  note: string
  level: PermissionLine['level']
}

export function place({ scope }: PermissionLine, labels: Labels, text: Words): string {
  if ('team' in scope) return labels.unit(scope.team)
  if ('unit' in scope) return labels.unit(scope.unit)
  return text.orgWide
}

function measureScope(lines: PermissionLine[], labels: Labels, text: Words) {
  if (lines.every((line) => line.rule === 'kpiInUse')) return text.inUse
  const operations = (action: 'changeKpi' | 'removeKpi', verb: string) => {
    const items = lines.flatMap((line) => line.action === action && 'kpi' in line.scope ? [labels.kpi(line.scope.kpi)] : [])
    return items.length === 0 ? undefined : verb + ' ' + items.join(' / ')
  }
  const addition = lines.find((line) => line.action === 'addKpi')
  return [
    addition && (addition.rule === 'kpiLimit' ? text.rule.kpiLimit : text.kpAdd),
    operations('changeKpi', text.kpEdit), operations('removeKpi', text.kpRemove),
  ].filter(Boolean).join(' · ')
}

function orgRows(group: PermissionGroup, labels: Labels, text: Words): Row[] {
  const kpis = group.lines.filter((line) => ['addKpi', 'changeKpi', 'removeKpi'].includes(line.action))
  const held = group.lines.filter((line) => line.action === 'approveHeldUnit' || line.action === 'approveHeldKpi')
  const combined = held.length === 2 && held[0]?.action !== held[1]?.action && held.every((line) => line.level === held[0]?.level && line.rule === held[0]?.rule)
  const rows: Row[] = []
  for (const line of group.lines) {
    const { action, rule, scope, level } = line
    if (kpis.includes(line)) {
      if (kpis.find((one) => one.level === level && one.rule === rule) !== line) continue
      const subset = kpis.filter((one) => one.level === level && one.rule === rule)
      const note = measureScope(subset, labels, text)
      const ids = subset.flatMap((one) => 'kpi' in one.scope ? [labels.kpi(one.scope.kpi)] : [])
      const name = rule === 'kpiInUse' ? text.kpi + ' · ' + ids.join(' / ') : text.kpi
      rows.push({ name, note, level })
    } else if (action === 'setFirstRecoveryKey') {
      rows.push({ name: text.recovery, note: rule === 'recoveryKeyExists' ? text.already : '', level })
    } else if (action === 'removeDelegation' && 'alsoRemoves' in scope) {
      rows.push({ name: text.revoke + ' · ' + labels.unit(scope.unit), note: scope.alsoRemoves.map(labels.unit).join(' / '), level })
    } else if (held.includes(line)) {
      if (combined && line !== held[0]) continue
      rows.push({ name: combined ? text.approve : text.action[action], note: rule === 'terminalOnly' ? text.terminal : '', level })
    }
  }
  return rows
}

function teamRow(line: PermissionLine, at: string, labels: Labels, text: Words): Row {
  const { action, rule, scope, level } = line
  const party = 'party' in scope && scope.party !== undefined ? labels.party(scope.party) : undefined
  const custody = 'custody' in scope && scope.custody !== undefined ? text.custody[scope.custody] : undefined
  const mode = rule === 'relay' || (action === 'answerRequest' && rule === 'addressee')
    ? custody === undefined ? text.pick : text.text
    : undefined
  return { name: text.action[action], note: [at, party, mode, custody].filter(Boolean).join(' · '), level }
}

const order = ['other', 'agents', 'teams', 'budget', 'over', 'targets', 'seats', 'remove', 'arm', 'bulk', 'unit'] as const
type Position = typeof order[number]
type ChangeRow = Row & { position: Position }

function changeRows(line: PermissionLine, at: string, key: PermissionUnit | undefined, labels: Labels, text: Words): ChangeRow[] {
  const { action, level, scope, rule } = line
  const row = (position: Position, name: string, detail?: string): ChangeRow =>
    ({ position, name, note: [at, detail].filter(Boolean).join(' · '), level })
  if (action === 'editWithinReach') return [
    row('agents', text.agentEdits), row('teams', text.unitEdits), row('targets', text.targets), row('seats', text.seatEdits),
  ]
  if (action === 'armUnitChange') return [text.action.inviteMember, text.register, text.delegate, text.move].map((name) => row('arm', name))
  if (action === 'setWeeklyBudget' && key?.kind === 'agent') return [row('budget', text.budget, text.totalUpTo(key.weeklyBudgetLimitUsd))]
  if (action === 'changeDelegatedUnit' && 'unit' in scope) return [{ position: 'unit', name: text.nameAndHead(labels.unit(scope.unit)), note: '', level }]
  if (action === 'removeWithinReach' && 'minimum' in scope) {
    if (level === 'needsApproval' || scope.minimum > 1) return [row('bulk', text.bulk, text.atLeast(scope.minimum))]
    return [row('remove', text.remove)]
  }
  if (action === 'exceedBudgetLimit') return [row('over', text.action[action])]
  return [row('other', text.action[action], action === 'signUnitVersion' ? text.rule[rule] : undefined)]
}

/** Expand only the lines the node supplied. Never calculate a level from a role or limit. */
export function rowsOf(group: PermissionGroup, labels: Labels, text: Words): Row[] {
  if (group.id === 'org') return orgRows(group, labels, text)
  const multiple = new Set(group.lines.map((line) => place(line, labels, text))).size > 1
  const at = (line: PermissionLine) => multiple ? place(line, labels, text) : ''
  const { lines } = group
  if (group.id !== 'change') return lines.map((line) => teamRow(line, at(line), labels, text))
  return lines.flatMap((line) => {
    const scope = line.scope
    const unit = 'unit' in scope ? scope.unit : undefined
    const key = group.units?.find((one) => one.unit === unit)
    if (line.action === 'exceedBudgetLimit' && key?.kind === 'agent' && line.level === 'cannot'
      && lines.some((other) => other.action === 'setWeeklyBudget' && 'unit' in other.scope && other.scope.unit === unit)) return []
    return changeRows(line, at(line), key, labels, text)
  }).toSorted((a, b) => order.indexOf(a.position) - order.indexOf(b.position))
}
