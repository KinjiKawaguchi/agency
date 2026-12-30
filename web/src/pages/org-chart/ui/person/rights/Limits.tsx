import type { PermissionUnit } from '@/api/calls/orgPermissions'
import { useI18n } from '@/i18n'
import type { Labels } from './labels'
import '@/i18n/areas/orgPermissions'

type Entry = readonly [string, number | string | null]

function Entries({ entries }: { entries: readonly Entry[] }) {
  return entries.map(([name, value]) => value === null || value === '' ? null : <small key={name}>{name} · {value}</small>)
}

export function Limits({ unit, labels }: { unit: PermissionUnit; labels: Labels }) {
  const { t, locale } = useI18n()
  const text = t.orgPermissions
  const list = new Intl.ListFormat(locale)
  const name = labels.unit(unit.unit)
  const agents = list.format(unit.agents.map(labels.party))
  const teams = list.format((unit.kind === 'person' ? unit.teams : unit.units).map(labels.unit))
  if (unit.kind === 'person') return (
    <span>
      {text.scope} · {name}
      <Entries entries={[
        [text.departments, list.format(unit.departments.map(labels.unit))], [text.teams, teams], [text.agents, agents],
        [text.maxUnits, unit.unitQuota], [text.maxAgents, unit.agentQuota],
      ]} />
    </span>
  )
  const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'long' })
  return (
    <span>
      {name} · {unit.wholeSubtree ? text.whole : text.named}
      <Entries entries={[
        [text.teams, teams], [text.agents, agents],
        [text.moreUnits, unit.additionalUnits], [text.moreAgents, unit.additionalAgents],
        [text.expires, unit.until === null ? null : date.format(new Date(unit.until))],
        [text.hour, unit.perHour], [text.day, unit.perDay],
        [text.current, `$${unit.weeklyBudgetTotalUsd}`], [text.ceiling, `$${unit.weeklyBudgetCeilingUsd}`], [text.limit, `$${unit.weeklyBudgetLimitUsd}`],
        [text.perVersion, unit.removalsPerVersion], [text.perHour, unit.removalsPerHour],
      ]} />
      {(unit.removableAgents.length > 0 || unit.removableSeats.length > 0) && (
        <small>{text.action.removeWithinReach}</small>
      )}
      <Entries entries={[
        [text.agents, list.format(unit.removableAgents.map(labels.party))], [text.seats, list.format(unit.removableSeats.map(labels.party))],
        [text.slots, unit.removableAgents.length > 0 ? unit.retirementSlots : null],
      ]} />
    </span>
  )
}
