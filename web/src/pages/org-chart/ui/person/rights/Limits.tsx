import { useId, useState } from 'react'
import { Icon } from '@/icons/Icon'
import type { PermissionLine, PermissionUnit } from '@/api/calls/orgPermissions'
import { useI18n } from '@/i18n'
import type { Labels } from './labels'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/orgPermissions'

type Entry = readonly [string, number | string | null]

function Entries({ entries }: { entries: readonly Entry[] }) {
  return entries.map(([name, value]) => value === null || value === '' ? null : <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)
}

export function Limits({ units, lines, labels }: { units: PermissionUnit[]; lines: PermissionLine[]; labels: Labels }) {
  const [open, setOpen] = useState(false)
  const id = useId()
  const text = useI18n().t.orgPermissions
  return (
    <>
      <PlainButton look="bare" className="may-head" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {text.limits}<Icon name="open" />
      </PlainButton>
      <div id={id} hidden={!open}>
        {units.map((unit) => (
          <dl key={unit.unit}>
            <UnitLimits unit={unit} labels={labels} />
            {lines.map(({ level, scope }) => 'minimum' in scope && scope.unit === unit.unit && (
              <div key={scope.minimum}>
                <dt>{text.removals} · {text.level[level]}</dt>
                <dd>{scope.minimum === scope.maximum ? scope.minimum : `${scope.minimum}–${scope.maximum}`}</dd>
              </div>
            ))}
          </dl>
        ))}
      </div>
    </>
  )
}

function UnitLimits({ unit, labels }: { unit: PermissionUnit; labels: Labels }) {
  const { t, locale } = useI18n()
  const text = t.orgPermissions
  const list = new Intl.ListFormat(locale)
  const name = labels.unit(unit.unit)
  const agents = list.format(unit.agents.map(labels.party))
  const teams = list.format((unit.kind === 'person' ? unit.teams : unit.units).map(labels.unit))
  if (unit.kind === 'person') return (
    <>
      <div><dt>{text.scope}</dt><dd>{name}</dd></div>
      <Entries entries={[
        [text.departments, list.format(unit.departments.map(labels.unit))], [text.teams, teams], [text.agents, agents],
        [text.maxUnits, unit.unitQuota], [text.maxAgents, unit.agentQuota],
      ]} />
    </>
  )
  const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'long' })
  return (
    <>
      <div><dt>{text.scope}</dt><dd>{name} · {unit.wholeSubtree ? text.whole : text.named}</dd></div>
      <Entries entries={[
        [text.teams, teams], [text.agents, agents],
        [text.moreUnits, unit.additionalUnits], [text.moreAgents, unit.additionalAgents],
        [text.expires, unit.until === null ? null : date.format(new Date(unit.until))],
        [text.hour, unit.perHour], [text.day, unit.perDay],
        [text.current, `$${unit.weeklyBudgetTotalUsd}`], [text.ceiling, `$${unit.weeklyBudgetCeilingUsd}`], [text.limit, `$${unit.weeklyBudgetLimitUsd}`],
        [text.perVersion, unit.removalsPerVersion], [text.perHour, unit.removalsPerHour],
      ]} />
      <Entries entries={[
        [text.removableAgents, list.format(unit.removableAgents.map(labels.party))], [text.removableSeats, list.format(unit.removableSeats.map(labels.party))],
        [text.slots, unit.removableAgents.length > 0 ? unit.retirementSlots : null],
      ]} />
    </>
  )
}
