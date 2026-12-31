import { useState } from 'react'
import type { HistoryEntry } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { failureText } from '@/api/failure'
import { historyQuery } from '@/api/lazyQueries/history'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf, errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { useReadParts } from '@/reading/useReadParts'
import { OrgFilter } from '@/shared/OrgFilter'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { useOrgScope } from '@/shared/useOrgScope'
import { Find, NotFound } from '../find/Find'
import { dayName } from './dayName'
import { daysOf, fits, linesOf, type Looked } from './historyLines'
import { GapRow, HistoryRow } from './HistoryRow'
import { KindFilters, useOwnWords } from './kinds'
import type { HistoryAccess } from './useHistoryAccess'
import './history.css'
import '@/i18n/areas/history'

interface SectionProps {
  /** What the owner's read of the org's history has shown so far: the page reads it, for its row in the menu and for this. */
  access: HistoryAccess
  /** The org the address names: shown alone until an org is chosen in the filter. Every org the owner can read is shown when absent or unknown, or the orgs chosen on this screen. */
  org: string | undefined
}

/** What the node says of the history of each org shown, for their owner: each change it keeps, newest first, with who signed it, when, and what it changed. */
export function HistorySection({ access, org }: SectionProps) {
  const { t } = useI18n()
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const scope = useOrgScope(me, 'history', access.status === 'available' ? access.orgs : [], org)
  const [asked, setAsked] = useState<Looked>({ words: '', kind: 'all' })
  // Only a node that gives the changes as fields tells their kinds: without them there is no filter, and none that was pressed stays in force.
  const hasKinds = useReadParts(scope.shown.map((id) => historyQuery(api, id))).some(({ reading }) => completeOf(reading)?.some((entry) => entry.changeDetails !== undefined) === true)
  const looked: Looked = hasKinds ? asked : { ...asked, kind: 'all' }
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.history.unavailable}</p>
  return (
    <div className="org-list">
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={t.history.org} onChoose={scope.choose} />
      <Find through={t.history.through} words={looked.words} onWords={(words) => setAsked({ ...looked, words })}>
        {hasKinds ? <KindFilters kind={looked.kind} onKind={(kind) => setAsked({ ...looked, kind })} /> : null}
      </Find>
      {scope.shown.map((id) => (
        <section key={id} aria-label={scope.shown.length > 1 ? scope.labelOf(id) : undefined}>
          {scope.shown.length > 1 ? (
            <h3 className="hs-org-name">
              <Icon name="org" />
              {scope.labelOf(id)}
            </h3>
          ) : null}
          <OrgHistory org={id} looked={looked} isAlone={scope.shown.length <= 1} />
        </section>
      ))}
    </div>
  )
}

const NONE: readonly HistoryEntry[] = []

function OrgHistory({ org, looked, isAlone }: { org: string; looked: Looked; isAlone: boolean }) {
  const { t, fmt } = useI18n()
  const api = useApi()
  const history = useRead(historyQuery(api, org))
  const own = useOwnWords(completeOf(history) ?? NONE)
  if (history.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(history.failures))}</p>
  if (history.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  if (history.value.length === 0) return <p className="empty">{t.history.empty}</p>
  // Under the name of the org where there are several.
  const Day = isAlone ? 'h3' : 'h4'
  const found = [...history.value].reverse().filter((entry) => fits(entry, looked, own))
  return (
    <>
      {found.length === 0 ? <NotFound /> : null}
      {daysOf(linesOf(found), fmt.dayWithYear).map((day) => (
        <div key={dayKey(day.lines[0])} className="hs-day">
          {day.at === undefined ? null : <Day className="hs-date">{dayName(day.at, { fmt, today: t.history.today, yesterday: t.history.yesterday })}</Day>}
          <ol className="hs-list">
            {day.lines.map((line) => ('gap' in line ? <GapRow key={`gap-${line.gap.last}`} {...line.gap} /> : <HistoryRow key={line.entry.version} org={org} entry={line.entry} looked={looked} own={own} />))}
          </ol>
        </div>
      ))}
    </>
  )
}

/** A day by the number of its newest line, since two days of a fork can have the same date. */
const dayKey = (line: ReturnType<typeof linesOf>[number] | undefined): string => (line === undefined ? '' : 'gap' in line ? `gap-${line.gap.last}` : String(line.entry.version))
