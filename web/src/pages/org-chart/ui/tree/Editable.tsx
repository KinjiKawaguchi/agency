import { createContext, useContext, type ReactNode } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { Loading, Skeleton } from '@/shared/Skeleton'
import type { Row } from '../../model/unitModel'
import '@/i18n/areas/orgUnits'

const source = onDemand(() => import('../edit/ChartEdit'))

export interface RowEditor {
  ordered: (rows: readonly Row[], views: readonly ReactNode[]) => readonly ReactNode[]
  end: () => ReactNode
  newPlace?: (agent: string, unit: string | undefined) => { isAlso: boolean; sitsIn: string | undefined } | undefined
  replacedHead?: (unit: string) => boolean
  grip: (row: Row) => ReactNode
  wrap: (row: Row, children: ReactNode) => ReactNode
  root: (children: ReactNode) => ReactNode
}

export type DrawTree = (edit?: RowEditor) => ReactNode
export const Editing = createContext<{ org: string | undefined; canWait: boolean; choose: (org?: string) => void } | undefined>(undefined)

export function EditButton({ finish, start }: { finish?: () => void; start?: () => void }) {
  const { t } = useI18n()
  const words = t.orgUnits.edit
  const label = finish === undefined ? words.open : words.finish
  return (
    <PlainButton className="chart-edit" look={finish === undefined ? 'outline' : 'primary'} title={label} aria-label={label}
      aria-pressed={finish !== undefined} onClick={finish ?? start}>
      <Icon name={finish === undefined ? 'edit' : 'check'} /><span>{finish === undefined ? words.open : words.done}</span>
      {!finish && <span className="chart-short">{words.short}</span>}
    </PlainButton>
  )
}

/** The normal tree keeps its search, scroll and folds. Only pressing the button asks for the editor. */
export function Editable({ chart, org, children }: { org: string; chart: OrgChart; children: DrawTree }) {
  const editing = useContext(Editing)
  if (!editing || (editing.org !== undefined && editing.org !== org)) return children()
  if (editing.org === undefined && (chart.org !== org || chart.shape !== 2)) return children()
  if (editing.org === undefined) return <><EditButton start={() => editing.choose(chart.org)} />{children()}</>
  const leave = () => editing.choose()
  return (
    <OnDemandPart source={source} shape={<Loading><Skeleton kind="short" /></Loading>}
      around={(notice) => <><EditButton finish={leave} />{notice}{children()}</>}>
      {({ ChartEdit }) => <ChartEdit canWait={editing.canWait} org={org} chart={chart} leave={leave}>{children}</ChartEdit>}
    </OnDemandPart>
  )
}
