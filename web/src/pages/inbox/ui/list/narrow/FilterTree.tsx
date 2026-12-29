import '@/i18n/areas/inboxPage'
import type { Me, OrgRef } from '@/api/clientApi'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { isSameFrom, type Conditions, type From } from '../../../model/conditions'
import type { Raiser } from './people'
import { PickTree, type Branch } from '@/shared/ui/pick-tree'
import './pick.css'

interface FilterTreeProps {
  me: Me
  raisers: readonly Raiser[]
  conditions: Conditions
  onChange: (next: Conditions) => void
}

const toggled = (list: readonly string[], value: string): string[] => (list.includes(value) ? list.filter((one) => one !== value) : [...list, value])
const toggledFrom = (list: readonly From[], { org, team, name }: From): From[] =>
  list.some((one) => isSameFrom(one, { org, team, name })) ? list.filter((one) => !isSameFrom(one, { org, team, name })) : [...list, { org, team, name }]

/** Whether what waits for another member is listed too, and the places and the people the list can be narrowed to, as one tree: the orgs (for someone who belongs to more than one), their teams, and in a team whoever raised a request. */
export function FilterTree({ me, raisers, conditions, onChange }: FilterTreeProps) {
  const { t } = useI18n()
  const text = t.inboxPage.filters
  const place = (id: string, name: string, under: readonly Branch[]): Branch => ({
    id,
    name,
    mark: <Icon name="org" />,
    isChosen: conditions.places.includes(id),
    toggle: () => onChange({ ...conditions, places: toggled(conditions.places, id) }),
    under,
  })
  const person = (raiser: Raiser): Branch => ({
    id: JSON.stringify([raiser.org, raiser.team, raiser.name]),
    name: raiser.name,
    mark: <WhoFace who={raiser} size="xs" />,
    isChosen: conditions.froms.some((from) => isSameFrom(from, raiser)),
    toggle: () => onChange({ ...conditions, froms: toggledFrom(conditions.froms, raiser) }),
    under: [],
  })
  const teamsOf = (org: OrgRef): readonly Branch[] => org.teams.map((team) => place(`${org.id}/${team.id}`, team.label, raisers.filter((one) => one.org === org.id && one.team === team.id).map(person)))
  const branches = me.orgs.length > 1 ? me.orgs.map((org) => place(org.id, org.label, teamsOf(org))) : me.orgs.flatMap(teamsOf)
  return (
    <>
      <label className="pick-row pick-others">
        <Checkbox checked={conditions.hasOthers} onChange={() => onChange({ ...conditions, hasOthers: !conditions.hasOthers })} />
        <Icon name="person" />
        <span className="pick-name">{text.withOthers}</span>
      </label>
      <PickTree branches={branches} label={text.tree} search={text.seek} none={text.nothingFound} />
    </>
  )
}
