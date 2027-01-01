import { useId, useState } from 'react'
import type { PermissionGroup, PermissionLine } from '@/api/calls/orgPermissions'
import { useI18n } from '@/i18n'
import { place, rowsOf } from './rows'
import { Icon } from '@/icons/Icon'
import type { Labels } from './labels'
import { Limits } from './Limits'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/orgPermissions'

function GroupIcon({ group }: { group: PermissionGroup['id'] }) {
  const name = group === 'see' ? 'view' : group === 'work' ? 'inbox' : group === 'change' ? 'edit' : 'key'
  return <Icon name={name} />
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
      {rowsOf(group, labels, text).map((line, index) => (
        <li key={index}>
          <span>{line.name}{line.note && <small>{line.note}</small>}</span>
          <Mark level={line.level} />
        </li>
      ))}
      {group.units && <li className="may-limits"><Limits units={group.units} lines={group.lines} labels={labels} /></li>}
    </ul>
  )
}

function Basis({ group }: { group: PermissionGroup }) {
  const { t, locale } = useI18n()
  const text = t.orgPermissions
  const key = group.units?.[0]
  if (key && group.units?.length === 1 && group.lines.every(({ scope }) => 'unit' in scope && scope.unit === key.unit)) {
    const end = key.kind === 'agent' && key.until !== null
      ? new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'long', day: 'numeric' }).format(new Date(key.until))
      : null
    return <small>{text.delegated}{end && (locale === 'ja' ? '・' : ' · ') + text.untilDay(end)}</small>
  }
  const reasons = [...new Set(group.lines.map((line) => text.rule[line.rule]))]
  return reasons.length === 1 ? <small>{reasons[0]}</small> : null
}

export function Rights({ group, labels, initial }: { group: PermissionGroup; labels: Labels; initial: boolean }) {
  const text = useI18n().t.orgPermissions
  const [open, setOpen] = useState(initial)
  const id = useId()
  const places = [...new Set(group.lines.map((line) => place(line, labels, text)))]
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
      <PlainButton look="bare" className="may-head" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {head}
        <span className="may-reach">
          {group.id === 'org' ? text.orgWide : places.length === 1 ? places[0] : `${places[0]} +${places.length - 1}`}
          {group.lines.some((line) => line.level === 'needsApproval') && <small className="may-level" data-level="needsApproval"><Icon name="person-check" />{text.some}</small>}
        </span>
        <Icon name="open" />
      </PlainButton>
      <div id={id} className="may-fold" data-open={open || undefined} inert={!open} aria-hidden={!open}>
        <Rows group={group} labels={labels} />
      </div>
    </li>
  )
}
