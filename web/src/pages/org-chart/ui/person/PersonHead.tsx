import type { ReactNode } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import type { StateKind } from '@/icons/registry'
import { treeOf } from '../../model/unitModel'
import { HeadBadge } from '../badges'
import { PageBar } from '../bar/PageBar'
import { PlaceLine } from '../place/PlaceLine'
import './person.css'
import '@/i18n/areas/orgUnits'
import '@/i18n/areas/unitPerson'

interface PersonHeadProps {
  org: string
  chart: OrgChart
  /** The unit the page was opened from, which "back" goes to on a phone. */
  unit: string | undefined
  member: OrgChart['members'][number]
  /** What they are doing, where the node says so: the mark at the corner of the face. */
  state?: StateKind | undefined
  /** What stands under the name after the place: what they are, and their state in words. */
  said: ReactNode
  /** What stands at the end of the bar. */
  end?: ReactNode
}

/** The bar over the page of a person or an agent: the face, the name, where they are and what they are doing, and that they head their unit. */
export function PersonHead({ org, chart, unit, member, state, said, end }: PersonHeadProps) {
  const { t } = useI18n()
  const from = chart.units.find((one) => one.id === unit)
  const way = member.unit === undefined ? [] : treeOf(chart).pathOf(member.unit)
  // One in no unit may be the head of the whole org.
  const isHead = (member.unit === undefined ? chart.head : way.at(-1)?.head) === member.id
  const also = chart.units.filter((one) => one.id !== member.unit && member.heads.includes(one.id))
  const [first] = also
  const words = t.unitPerson.head
  return (
    <PageBar
      org={org}
      back={{ unit: from?.id, label: from?.label ?? t.orgUnits.page.back }}
      face={<WhoFace who={{ name: member.label, kind: member.kind === 'agent' ? 'agent' : 'human' }} size="md" state={state} />}
      title={member.label}
      place={
        <div className="person-where">
          <PlaceLine org={chart.label} way={way.map((one) => one.label)} name={member.label} />
          {first === undefined ? null : <span className="person-also">{also.length === 1 ? words.alsoOne(first.label) : words.alsoMany(also.length)}</span>}
          {said}
        </div>
      }
      titleBadge={isHead ? <HeadBadge isAlso={false} /> : undefined}
      end={end}
    />
  )
}
