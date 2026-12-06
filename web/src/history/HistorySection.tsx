import { useApi } from '../api/context'
import { failureText } from '../api/failure'
import { meQuery } from '../api/queries'
import { historyQuery } from '../api/lazyQueries/history'
import { useI18n } from '../i18n'
import { completeOf, errorOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useReadPages } from '../reading/useReadPages'
import { Loading, Skeleton } from '../shared/Skeleton'
import { VersionRow } from './VersionRow'
import type { HistoryAccess } from './useHistoryAccess'
import './history.css'
import '../i18n/areas/history'

interface SectionProps {
  /** What the owner's read of the org's history has shown so far: the settings row reads it, for the list and for this. */
  access: HistoryAccess
  /** The org to show; the first the owner can read when absent or unknown. */
  org: string | undefined
  onChange: (org: string) => void
}

/** What the node says of an org's history, for its owner: each version it keeps, oldest first, with who signed it, when, and what it changed. The settings row names it. */
export function HistorySection({ access, org, onChange }: SectionProps) {
  const { t } = useI18n()
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  if (access.status === 'loading') return <Loading><Skeleton kind="short" /></Loading>
  if (access.status === 'unknown') return <p className="empty" role="alert">{failureText(t, access.error)}</p>
  if (access.status === 'none') return <p className="empty">{t.history.unavailable}</p>
  const chosen = access.orgs.find((one) => one === org) ?? access.orgs[0]
  const labels = new Map((me?.orgs ?? [] /* stand-in-ok(routing): names for the orgs of the picker; an org with no name here is listed by its id */).map((one) => [one.id, one.label]))
  return (
    <>
      {chosen === undefined ? null : (
        <>
          {access.orgs.length > 1 ? (
            <label className="hs-org">
              <span className="muted">{t.history.org}</span>
              <select value={chosen} onChange={(event) => onChange(event.target.value)}>
                {access.orgs.map((one) => (
                  <option key={one} value={one}>{labels.get(one) ?? one}</option>
                ))}
              </select>
            </label>
          ) : null}
          <OrgHistory key={chosen} org={chosen} />
        </>
      )}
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
