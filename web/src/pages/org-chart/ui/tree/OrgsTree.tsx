import { useContext, useState, type ReactNode } from 'react'
import type { Me, OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { completeOf } from '@/reading/reading'
import { useReadParts } from '@/reading/useReadParts'
import { rootOf, rowsOf, treeOf, type OpenBeside } from '../../model/unitModel'
import { EditButton, Editing, mayChange } from './Editable'
import { InPane, usePane, type Only, type Place } from './pane'
import { TreeSearch } from './TreeSearch'
import { TreeScroller } from './UnitTree'
import { isFoundByName } from './unitSearch'
import { narrowedBy } from './useTreeSearch'
import './orgsTree.css'

/** What is open beside the trees, and the organization it is of; nothing while nothing is. */
export type OpenIn = (OpenBeside & { org: string }) | undefined

const NONE_FOLDED: ReadonlySet<string> = new Set()

/** Whether the words of the search leave anything of an organization, or of the unit of it that is shown alone. */
function isFound(chart: OrgChart, query: string, unit: string | undefined): boolean {
  const tree = treeOf(chart)
  return (unit === undefined && isFoundByName(chart.label, query)) || rowsOf(tree, NONE_FOLDED, {}, narrowedBy(chart, tree, query, true), unit).length > 0
}

/** The part shown alone, of the one asked for: what is opened outside it brings every organization back, so that what is open is always in the tree. */
function shownAlone(asked: Only | undefined, chart: OrgChart | undefined, open: OpenIn): Only | undefined {
  if (asked === undefined || chart === undefined || (open !== undefined && open.org !== asked.org)) return undefined
  if (asked.unit === undefined) return asked
  const beside: OpenBeside = open ?? { unit: undefined, person: undefined, seat: undefined }
  return rootOf(treeOf(chart), asked.unit, beside) === undefined ? undefined : asked
}

/** The elements that an organization draws its button, its way and its bar into. */
function usePlaces() {
  const [places, setPlaces] = useState<Partial<Record<Place, HTMLElement>>>({})
  const [refs] = useState(() => {
    const at = (place: Place) => (element: HTMLElement | null): void => setPlaces((now) => ({ ...now, [place]: element ?? undefined }))
    return { button: at('button'), way: at('way'), bar: at('bar') }
  })
  return { places, refs }
}

/** The one button that begins and ends the editing. While an organization has the session it draws its own here, which knows whether its draft has a change. */
function PageButton({ orgs, charts, isSettled }: { orgs: Me['orgs']; charts: readonly (OrgChart | undefined)[]; isSettled: boolean }) {
  const editing = useContext(Editing)
  if (editing === undefined || orgs.some((one) => one.id === editing.org)) return null
  if (orgs.some((one, index) => mayChange(editing.roots, one.id, charts[index]))) {
    return editing.isOn ? <EditButton finish={() => editing.choose()} /> : <EditButton start={() => editing.turn(true)} />
  }
  return editing.roots.length > 0 && !isSettled ? <EditButton pending /> : null
}

interface Props {
  /** In the order of the account's list. */
  orgs: Me['orgs']
  open: OpenIn
  /** The tree of one of them, or what stands for it while it is read or cannot be. */
  children: (org: Me['orgs'][number]) => ReactNode
}

/**
 * Several organizations in one tree, each a row at the top with what is in it under it. The search, the edit button and the way to a part shown alone are one for all of them. An
 * organization that is out of sight (the words find nothing in it, or another is shown alone) stays in the page, so that a draft of it is kept.
 */
export function OrgsTree({ orgs, open, children }: Props) {
  const api = useApi()
  const pane = usePane()
  const { places, refs } = usePlaces()
  const readings = useReadParts(orgs.map((one) => orgChartQuery(api, one.id))).map((part) => part.reading)
  const charts = readings.map(completeOf)
  const isSettled = readings.every((reading) => reading.status !== 'loading')
  const only = shownAlone(pane.only, charts[orgs.findIndex((one) => one.id === pane.only?.org)], open)
  // One that is not read may hold what is looked for: it stays, and nothing is said to be missing.
  const isIn = orgs.map((one, index) => {
    const chart = charts[index]
    if (only !== undefined && only.org !== one.id) return false
    return pane.query.trim() === '' || chart === undefined || isFound(chart, pane.query, only?.unit)
  })
  return (
    <InPane value={{ ...pane, only, isSettled, places, nameOf: (org) => orgs.find((one) => one.id === org)?.label }}>
      <section className="units-of-org">
        <div ref={refs.button} className="orgs-place" />
        <PageButton orgs={orgs} charts={charts} isSettled={isSettled} />
        <TreeSearch query={pane.query} onChange={pane.setQuery} isNothing={!isIn.includes(true)} />
        <div ref={refs.way} className="orgs-place" />
        <TreeScroller box={pane.scroller}>
          {orgs.map((one, index) => (
            <section key={one.id} className="org-part" aria-label={one.label} hidden={isIn[index] !== true}>
              {children(one)}
            </section>
          ))}
        </TreeScroller>
        <div ref={refs.bar} className="orgs-place" />
      </section>
    </InPane>
  )
}
