import { Icon } from '@/icons/Icon'
import { printable } from '@/shared/printable'
import type { ReactNode } from 'react'
import type { Choice } from './Choice'

export type ChoiceUnit = { id: string; label: string; parent?: string | undefined }

export function ChoiceTree({ units, options, row }: {
  units: readonly ChoiceUnit[]
  options: readonly Choice[]
  row: (one: Choice) => ReactNode
}) {
  const chosen = new Map(options.filter(one => one.kind === 'team').map(one => [one.id, one]))
  const people = options.filter(one => one.kind !== 'team')
  const known = new Set(units.map(one => one.id))
  const roots = [
    ...options.filter(one => one.kind === 'team' && !known.has(one.id)),
    ...people.filter(one => one.unit === undefined || !known.has(one.unit)),
  ]
  const branch = (unit: ChoiceUnit): ReactNode => {
    const choice = chosen.get(unit.id)
    const below = units.filter(one => one.parent === unit.id).map(branch).filter(Boolean)
    const members = people.filter(one => one.unit === unit.id).map(one => <li key={one.id}>{row(one)}</li>)
    if (!choice && below.length + members.length === 0) return null
    return <li key={unit.id}>
      {choice ? row(choice) : <span className="team-picker-branch"><Icon name="org-chart" />{printable(unit.label)}</span>}
      {below.length + members.length > 0 && <ul>{members}{below}</ul>}
    </li>
  }
  return <ul className="team-picker-tree">
    {roots.map(one => <li key={one.id}>{row(one)}</li>)}
    {units.filter(unit => unit.parent === undefined || !known.has(unit.parent)).map(branch)}
  </ul>
}
