import type { OrgChart } from '@/api/clientApi'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { treeOf } from '../../model/unitModel'
import { PageBar } from '../bar/PageBar'
import { PlaceLine } from '../place/PlaceLine'
import './person.css'
import '@/i18n/areas/orgUnits'

interface Props {
  org: string
  chart: OrgChart
  unit: string | undefined
  member: string
}

/** The page of a person or an agent while its files come: the way back, the face, the name and where they are, which the chart already tells, stand where the page has them, and what is read for the page is bars. */
export function PersonPageShape({ org, chart, unit, member: id }: Props) {
  const { t } = useI18n()
  const member = chart.members.find((one) => one.id === id)
  const from = chart.units.find((one) => one.id === unit)
  const back = { unit: from?.id, label: from?.label ?? t.orgUnits.page.back }
  return (
    <div className="unit-page">
      {member === undefined ? (
        <PageBar org={org} back={back} />
      ) : (
        <PageBar
          org={org}
          back={back}
          face={<WhoFace who={{ name: member.label, kind: member.kind === 'agent' ? 'agent' : 'human' }} size="md" />}
          title={member.label}
          place={
            <div className="person-where">
              {member.unit === undefined ? (
                // One in no unit has that line too, once the page is read: a space holds its height.
                <>
                  {'\u00a0'}
                  <Skeleton kind="short" />
                </>
              ) : (
                <PlaceLine org={chart.label} way={treeOf(chart).pathOf(member.unit).map((one) => one.label)} name={member.label} />
              )}
            </div>
          }
        />
      )}
      <div className="unit-body">
        <Loading>
          <Skeleton kind="short" />
          <Skeleton />
        </Loading>
      </div>
    </div>
  )
}
