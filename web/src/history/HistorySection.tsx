import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery } from '../api/queries'
import { historyQuery } from '../api/lazyQueries/history'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useReadPages } from '../reading/useReadPages'
import { OrgFilter } from '../shared/OrgFilter'
import { Loading, Skeleton } from '../shared/Skeleton'
import { useOrgScope } from '../shared/useOrgScope'
import { VersionRow } from './VersionRow'
import type { HistoryAccess } from './useHistoryAccess'
import './history.css'
import '../i18n/areas/history'

interface SectionProps {
  /** What the owner's read of the org's history has shown so far: the settings row reads it, for the list and for this. */
  access: HistoryAccess
  /** The org the address names: shown alone until an org is chosen in the filter. Every org the owner can read is shown when absent or unknown, or the orgs chosen on this screen. */
  org: string | undefined
}

/** What the node says of the history of each org shown, for their owner: each version it keeps, oldest first, with who signed it, when, and what it changed. The settings row names it. */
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
  const history = useReadPages(historyQuery(api, org))
  if (history.reading.status === 'unreadable') return <p className="empty" role="alert">{failureText(t, errorOf(history.reading.failures))}</p>
  if (history.reading.status !== 'complete') return <Loading quiet><Skeleton kind="short" /></Loading>
  const entries = history.reading.value.flatMap((page) => page.entries)
  return (
    <>
      {entries.length === 0 ? (
        <p className="muted">{t.history.empty}</p>
      ) : (
        <ol className="hs-list">
          {entries.map((entry) => (
            <VersionRow key={entry.version} entry={entry} />
          ))}
        </ol>
      )}
      {history.hasNextPage ? (
        <div className="hs-more">
          {history.moreFailure === undefined ? null : <p className="empty" role="alert">{t.history.moreFailed(failureText(t, history.moreFailure))}</p>}
          <button className="btn small" type="button" disabled={history.isFetchingNextPage} onClick={history.fetchNextPage}>
            {history.isFetchingNextPage ? t.history.loadingMore : history.moreFailure !== undefined ? t.history.retry : t.history.more}
          </button>
        </div>
      ) : null}
      <p className="muted hs-source">{t.history.source(`/api/orgs/${encodeURIComponent(org)}/history`)}</p>
    </>
  )
}
