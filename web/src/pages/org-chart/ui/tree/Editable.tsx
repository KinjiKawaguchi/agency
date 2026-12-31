import { createContext, useCallback, useContext, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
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

/** What a unit says of a change under it; the organization itself, for no unit. */
export type UnitMarker = (unit?: string) => string | undefined
export type DrawTree = (edit?: RowEditor, mark?: UnitMarker) => ReactNode
type Panel = { kind: 'team' | 'agent' | 'org'; id: string; element: HTMLElement }

/** The chart keeps one session. Its settings render at the open place: of a team, an agent, or the organization. */
export function useEditing(canWait: boolean, roots: readonly string[]) {
  const [org, select] = useState<string>()
  const [team, open] = useState<string>()
  const [panel, place] = useState<Panel>()
  // The name of the team that begins the session, for the draft to take once it is there.
  const [first, begin] = useState<string>()
  const choose = (org?: string, unit?: string, first?: string) => {
    select(org)
    open(unit)
    begin(first)
  }
  return { org, choose, canWait, team, panel, place, roots, first, taken: () => begin(undefined) }
}
export const Editing = createContext<ReturnType<typeof useEditing> | undefined>(undefined)

export function useSettings(org: string, shape?: number) {
  const editing = useContext(Editing)
  if (shape === 2 && editing?.roots.includes(org) && (!editing.org || editing.org === org)) return editing
}

export function SettingsSlot({ kind, id }: Pick<Panel, 'kind' | 'id'>) {
  const place = useContext(Editing)?.place
  const attach = useCallback((element: HTMLElement | null) => {
    place?.(element ? { element, kind, id } : undefined)
  }, [place, kind, id])
  return <div className={{ team: 'team-slot', agent: 'agent-slot', org: 'org-teams' }[kind]} ref={attach} />
}

export function EditButton({ finish, start, pending }: { finish?: () => void; start?: () => void; pending?: boolean }) {
  const { t } = useI18n()
  const words = t.orgUnits.edit
  const label = finish === undefined ? words.open : words.finish
  return (
    <PlainButton className="chart-edit" look={finish === undefined ? 'outline' : 'primary'} title={label} aria-label={label}
      aria-pressed={finish !== undefined} aria-hidden={pending || undefined} disabled={pending} onClick={finish ?? start}>
      <Icon name={finish === undefined ? 'edit' : 'check'} /><span>{finish === undefined ? words.open : words.done}</span>
      {!finish && <span className="chart-short">{words.short}</span>}
    </PlainButton>
  )
}

/** The normal tree keeps its search, scroll and folds. Only pressing the button asks for the editor. */
export function Editable({ chart, org, children }: { org: string; chart: OrgChart; children: DrawTree }) {
  const editing = useContext(Editing)
  const { t } = useI18n()
  if (!editing || (editing.org !== undefined && editing.org !== org)) return children()
  if (editing.org === undefined && (chart.org !== org || chart.shape !== 2)) return children()
  if (editing.org === undefined) return <><EditButton start={() => editing.choose(chart.org)} />{children()}</>
  const leave = () => editing.choose()
  const ownPanel = editing.panel?.kind === 'agent' ? undefined : editing.panel?.element
  const showNotice = (notice: ReactNode) => {
    if (ownPanel === undefined) return notice
    return createPortal(<div className="settings-notice">
      <PlainButton look="outline" onClick={leave}>{t.icons.words.back}</PlainButton>
      {notice}
    </div>, ownPanel)
  }
  return (
    <OnDemandPart source={source} shape={<Loading><Skeleton kind="short" /></Loading>}
      around={(notice) => <><EditButton finish={leave} />{showNotice(notice)}{children()}</>}>
      {({ ChartEdit }) => <ChartEdit canWait={editing.canWait} org={org} chart={chart} leave={leave}>{children}</ChartEdit>}
    </OnDemandPart>
  )
}
