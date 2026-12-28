import { Link } from '@tanstack/react-router'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Face } from '@/people/Face'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { treeOf } from '../../model/unitModel'
import { PlaceLine } from '../place/PlaceLine'
import './person.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/unitPerson'

interface Props {
  org: string
  chart: OrgChart
  unit: string | undefined
  member: string
}

/** The page of a person or an agent while its files come: the way back and the head, which the chart already tells, stand where the page has them, and what is read for the page is bars. */
export function PersonPageShape({ org, chart, unit, member: id }: Props) {
  const { t } = useI18n()
  const text = t.unitPerson
  const member = chart.members.find((one) => one.id === id)
  const back = chart.units.find((one) => one.id === unit)
  return (
    <div className="person-page">
      <Link className="unit-back person-back" to="/org/{-$org}/{-$unit}" params={{ org, unit }}>
        {text.back(back?.label ?? t.orgUnits.page.back)}
      </Link>
      {member === undefined ? null : (
        <header className="person-head">
          <Face label={member.label} kind={member.kind === 'agent' ? 'agent' : 'human'} size="lg" />
          <div className="person-head-text">
            <h2>{member.label}</h2>
            <p className="muted">{member.kind === 'agent' ? text.kinds.agent : text.kinds.person}</p>
            {member.unit === undefined ? null : <PlaceLine org={chart.label} way={treeOf(chart).pathOf(member.unit).map((one) => one.label)} name={member.label} />}
          </div>
        </header>
      )}
      <Loading>
        <Skeleton kind="short" />
        <Skeleton />
      </Loading>
    </div>
  )
}
