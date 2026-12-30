import { useId, useState } from 'react'
import type { PermissionGroup, PermissionLine } from '@/api/calls/orgPermissions'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { Icon } from '@/icons/Icon'
import type { Labels } from './labels'
import { Limits } from './Limits'
import '@/i18n/areas/orgPermissions'

type Words = Messages['orgPermissions']

function GroupIcon({ group }: { group: PermissionGroup['id'] }) {
  if (group === 'see') return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
      <path d="M3 12c2-3.9 5.2-6 9-6s7 2.1 9 6c-2 3.9-5.2 6-9 6s-7-2.1-9-6z" />
      <circle cx="12" cy="12" r="2.7" />
    </svg>
  )
  return <Icon name={group === 'work' ? 'inbox' : group === 'change' ? 'edit' : 'key'} />
}

function place({ scope }: PermissionLine, labels: Labels): string {
  if ('team' in scope) return labels.unit(scope.team)
  if ('unit' in scope) return labels.unit(scope.unit)
  return labels.org
}

function scopeOf(line: PermissionLine, labels: Labels, text: Words, group: PermissionGroup) {
  const { scope, rule } = line
  const at = place(line, labels)
  const basis = text.rule[rule]
  if (line.action === 'setWeeklyBudget' && 'unit' in scope) {
    const key = group.units?.find((one) => one.unit === scope.unit)
    if (key?.kind === 'agent') return `${at} · ${text.limit} $${key.weeklyBudgetLimitUsd} · ${basis}`
  }
  if ('kpi' in scope) return `${at} · ${labels.kpi(scope.kpi)} · ${basis}`
  if ('alsoRemoves' in scope && scope.alsoRemoves.length > 0) {
    return `${at} · ${text.also} ${scope.alsoRemoves.map(labels.unit).join(' / ')} · ${basis}`
  }
  if ('team' in scope) {
    const choice = rule === 'addressee' || rule === 'relay'
    const custody = scope.custody === undefined ? undefined : text.custody[scope.custody]
    const format = line.action === 'answerRequest' || line.action === 'answerFor'
    const mode = format && choice ? custody === undefined ? text.pick : text.text : undefined
    return [at, scope.party === undefined ? undefined : labels.party(scope.party), mode, custody, basis].filter(Boolean).join(' · ')
  }
  if ('minimum' in scope) {
    const range = scope.minimum === scope.maximum ? scope.minimum : `${scope.minimum}–${scope.maximum}`
    return `${at} · ${text.removals} ${range} · ${basis}`
  }
  return `${at} · ${basis}`
}

function Mark({ level }: Pick<PermissionLine, 'level'>) {
  const word = useI18n().t.orgPermissions.level[level]
  if (level === 'needsApproval') return <span className="may-level" data-level={level}><Icon name="person-check" />{word}</span>
  return (
    <span className="may-level" data-level={level} role="img" aria-label={word} title={word}>
      {level === 'can' ? <Icon name="check" /> : <span aria-hidden="true">−</span>}
    </span>
  )
}

function Rows({ group, labels }: { group: PermissionGroup; labels: Labels }) {
  const text = useI18n().t.orgPermissions
  return (
    <ul>
      {group.lines.map((line, index) => (
        <li key={index}>
          <span>{text.action[line.action]}<small>{scopeOf(line, labels, text, group)}</small></span>
          <Mark level={line.level} />
        </li>
      ))}
      {group.units?.map((unit) => <li key={unit.unit}><Limits unit={unit} labels={labels} /></li>)}
    </ul>
  )
}

function Basis({ group }: { group: PermissionGroup }) {
  const { t, locale } = useI18n()
  const text = t.orgPermissions
  const key = group.units?.[0]
  if (key && group.units?.length === 1 && group.lines.every(({ scope }) => 'unit' in scope && scope.unit === key.unit)) {
    if (key.kind === 'person') return <small>{text.rule.personUnitKey}</small>
    const end = key.until === null ? null : new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(new Date(key.until))
    return <small>{text.rule.agentUnitKey}{end && ` · ${text.expires} ${end}`}</small>
  }
  const reasons = [...new Set(group.lines.map((line) => text.rule[line.rule]))]
  return reasons.length === 1 ? <small>{reasons[0]}</small> : null
}

export function Rights({ group, labels, initial }: { group: PermissionGroup; labels: Labels; initial: boolean }) {
  const text = useI18n().t.orgPermissions
  const [open, setOpen] = useState(initial)
  const id = useId()
  const places = [...new Set(group.lines.map((line) => place(line, labels)))]
  const head = (
    <>
      <span className="may-icon"><GroupIcon group={group.id} /></span>
      <span className="may-name"><b>{text.group[group.id]}</b><Basis group={group} /></span>
    </>
  )
  if (group.lines.length === 0) {
    return <li className="may-group"><div className="may-head">{head}<small className="muted">{text.unknown}</small></div></li>
  }
  return (
    <li className="may-group">
      <button type="button" className="may-head" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {head}
        <span className="may-reach">
          {places.length === 1 ? places[0] : `${places[0]} +${places.length - 1}`}
          {group.lines.some((line) => line.level === 'needsApproval') && <small className="may-level" data-level="needsApproval"><Icon name="person-check" />{text.some}</small>}
        </span>
        <Icon name="open" />
      </button>
      <div id={id} className="may-fold" data-open={open || undefined} inert={!open} aria-hidden={!open}>
        <Rows group={group} labels={labels} />
      </div>
    </li>
  )
}
