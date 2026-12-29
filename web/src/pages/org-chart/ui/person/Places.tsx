import { Link } from '@tanstack/react-router'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { treeOf } from '../../model/unitModel'
import '@/i18n/areas/unitPerson'

/** The units a member is in: the one they sit in, and the others they head, each with the units above it. */
export function Places({ org, chart, member }: { org: string; chart: OrgChart; member: OrgChart['members'][number] }) {
  const { t } = useI18n()
  const text = t.unitPerson.where
  const places = chart.units.filter((one) => one.id === member.unit || member.heads.includes(one.id))
  if (places.length === 0) return null
  const tree = treeOf(chart)
  return (
    <Part title={text.title} icon="org">
      <ul className="person-rows">
        {places.map((place) => {
          const isMain = place.id === member.unit
          const tags = [places.length > 1 ? (isMain ? text.main : text.also) : '', place.head === member.id ? text.head : ''].filter((tag) => tag !== '')
          const above = tree.pathOf(place.id).slice(0, -1)
          return (
            <li key={place.id} className="person-row person-place">
              <Icon name="people" />
              <span className="person-row-main">
                {above.length === 0 ? null : <small className="muted">{above.map((one) => `${one.label} › `).join('')}</small>}
                <Link className="person-link" to="/org/{-$org}/{-$unit}" params={{ org, unit: place.id }}>
                  {place.label}
                </Link>
              </span>
              <span className="muted">{tags.join(' · ')}</span>
            </li>
          )
        })}
      </ul>
    </Part>
  )
}
