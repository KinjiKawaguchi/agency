import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import type { OrgChart } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import { Loading, Skeleton } from '@/shared/Skeleton'
import type { Row } from '../../model/unitModel'
import { AtPlace } from './AtPlace'
import { InPane } from './pane'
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

/** The organization of the session, and the name of the team that begins it, until the draft is there to take it. */
type Held = { org?: string | undefined; first?: string | undefined }

/**
 * The chart keeps one session, of one organization (`org`). Its settings render at the open place: of a team, an agent, or the organization. Where several organizations
 * stand in one tree, each that may be changed is ready to begin it while editing is on (`isOn`), and the first change `hold`s it for its organization.
 */
export function useEditing(canWait: boolean, roots: readonly string[]) {
  const [{ org, first }, keep] = useState<Held>({}) // stand-in-ok(device): no session until the viewer begins one here
  // Whether the rows have their controls. Begun from a team's settings, the chart beside them only marks what changes.
  const [isOn, turn] = useState(false)
  const [team, open] = useState<string>()
  const [panel, place] = useState<Panel>()
  const choose = (next?: string, unit?: string, first?: string) => {
    keep({ org: next, first })
    if (next === undefined) turn(false)
    else if (next !== org && unit === undefined && first === undefined) turn(true)
    open(unit)
  }
  const hold = useCallback((next: string) => keep((now) => (now.org === undefined ? { org: next } : now)), [])
  const release = useCallback((held: string) => keep((now) => (now.org === held ? {} : now)), [])
  // The settings that asked for the first team are closed before the draft took it: neither the team nor the session is wanted any more.
  const forget = useCallback(() => keep((now) => (now.first === undefined ? now : {})), [])
  return { org, choose, isOn, turn, hold, release, canWait, team, panel, place, roots, first, forget, taken: () => keep({ org }) }
}
export const Editing = createContext<ReturnType<typeof useEditing> | undefined>(undefined)

export function useSettings(org: string, shape?: number) {
  const editing = useContext(Editing)
  if (shape === 2 && editing?.roots.includes(org) && (!editing.org || editing.org === org)) return editing
}

/** Whether the viewer may change an organization here: only the one who holds its root key, and only a chart written in units. */
export const mayChange = (roots: readonly string[], org: string, chart: OrgChart | undefined): boolean => roots.includes(org) && chart?.org === org && chart.shape === 2

/** Why an organization among several has no controls while editing is on: it is not the viewer's to change, or the changes of another come first. */
export function useWhyFixed(org: string, chart: OrgChart): string | undefined {
  const { t } = useI18n()
  const editing = useContext(Editing)
  const shared = useContext(InPane)
  if (shared === undefined || !editing?.isOn || editing.org === org) return undefined
  if (!mayChange(editing.roots, org, chart)) return t.orgUnits.edit.fixed
  const first = editing.org === undefined ? undefined : shared.nameOf(editing.org)
  return first === undefined ? undefined : t.orgUnits.edit.later(first)
}

/**
 * Among several organizations, takes the session for this one once its draft has a change, and gives it back once nothing of it is left: no change, and no settings open.
 * So no two organizations have a draft at a time, and none is lost for another. The settings of the organization itself do not keep it: they list its teams without a draft too.
 * An organization that stands alone gives it back once its last change is undone, unless its chart is being edited.
 */
export function useHold(org: string, isDirty: boolean) {
  const editing = useContext(Editing)
  const isAmongOthers = useContext(InPane) !== undefined
  const isUsed = isDirty || editing?.team !== undefined || (editing?.panel !== undefined && editing.panel.kind !== 'org') || editing?.first !== undefined
  const isOn = editing?.isOn === true
  const was = useRef({ isUsed: false, isDirty: false })
  const hold = editing?.hold
  const release = editing?.release
  useEffect(() => {
    const isOver = isAmongOthers ? was.current.isUsed : was.current.isDirty && !isOn
    if (isAmongOthers && isDirty) hold?.(org)
    else if (isOver && !isUsed) release?.(org)
    was.current = { isUsed, isDirty }
  }, [org, isAmongOthers, isOn, isDirty, isUsed, hold, release])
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

/** The button of the session: beside its tree, or, among several organizations, over them all, where it is that of the one that holds the session. */
export function SessionButton({ org, ...button }: { org: string } & Parameters<typeof EditButton>[0]) {
  const editing = useContext(Editing)
  const isAmongOthers = useContext(InPane) !== undefined
  if (isAmongOthers && editing?.org !== org) return null
  return <AtPlace place="button"><EditButton {...button} /></AtPlace>
}

/** The normal tree keeps its search, scroll and folds. Only pressing the button asks for the editor. */
export function Editable({ chart, org, children }: { org: string; chart: OrgChart; children: DrawTree }) {
  const editing = useContext(Editing)
  const isAmongOthers = useContext(InPane) !== undefined
  const { t } = useI18n()
  if (!editing || (editing.org !== undefined && editing.org !== org)) return children()
  if (editing.org === undefined && (chart.org !== org || chart.shape !== 2)) return children()
  if (editing.org === undefined && !isAmongOthers) return <><EditButton start={() => editing.choose(chart.org)} />{children()}</>
  if (editing.org === undefined && !(editing.isOn && mayChange(editing.roots, org, chart))) return children()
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
      around={(notice) => <><SessionButton org={org} finish={leave} />{showNotice(notice)}{children()}</>}>
      {({ ChartEdit }) => <ChartEdit canWait={editing.canWait} org={org} chart={chart} leave={leave}>{children}</ChartEdit>}
    </OnDemandPart>
  )
}
