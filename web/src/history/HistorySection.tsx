import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery } from '../api/queries'
import { historyQuery } from '../api/lazyQueries/history'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { OrgFilter } from '../shared/OrgFilter'
import { Loading, Skeleton } from '../shared/Skeleton'
import { useOrgScope } from '../shared/useOrgScope'
import { VersionRow } from './VersionRow'
import type { HistoryAccess } from './useHistoryAccess'
import './history.css'
import '../i18n/areas/history'

interface SectionProps {
  /** What the owner's read of the org's history has shown so far: the page reads it, for its row in the menu and for this. */
  access: HistoryAccess
  /** The org the address names: shown alone until an org is chosen in the filter. Every org the owner can read is shown when absent or unknown, or the orgs chosen on this screen. */
  org: string | undefined
}

/** What the node says of the history of each org shown, for their owner: each version it keeps, newest first, with who signed it, when, and what it changed. The settings row names it. */
export function HistorySection({ access, org }: SectionProps) {
  const { t } = useI18n()
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const scope = useOrgScope(me, 'history', access.status === 'available' ? access.orgs : [], org)
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.history.unavailable}</p>
  return (
    <>
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={t.history.org} onChoose={scope.choose} />
      {scope.shown.map((id) => (
        <section key={id} aria-label={scope.shown.length > 1 ? scope.labelOf(id) : undefined}>
          {scope.shown.length > 1 ? <h3 className="hs-org-name">{scope.labelOf(id)}</h3> : null}
          <OrgHistory org={id} />
        </section>
      ))}
    </>
  )
}

function OrgHistory({ org }: { org: string }) {
  const { t } = useI18n()
  const api = useApi()
  const history = useRead(historyQuery(api, org))
  if (history.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(history.failures))}</p>
  if (history.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  const newestFirst = [...history.value].reverse()
  return (
    <>
      {newestFirst.length === 0 ? (
        <p className="muted">{t.history.empty}</p>
      ) : (
        <ol className="hs-list">
          {newestFirst.map((entry) => (
            <VersionRow key={entry.version} entry={entry} />
          ))}
        </ol>
      )}
      <p className="muted hs-source">{t.history.source(`/api/orgs/${encodeURIComponent(org)}/history`)}</p>
    </>
  )
}
