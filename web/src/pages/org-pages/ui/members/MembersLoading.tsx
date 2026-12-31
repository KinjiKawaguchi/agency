import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { useI18n } from '@/i18n'
import { readAgain } from '@/reading/readAgain'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import './membersLoading.css'
import '@/i18n/areas/members'

const ROWS = 7
const OFFER_RETRY_MS = 4_000

const Rows = () => Array.from({ length: ROWS }, (_, row) => (
  <div className="mb-loading-row" key={row}>
    <Skeleton kind="box" />
    <Skeleton />
  </div>
))

/** The rows of a list whose heading is there already, while they come. */
export const RowsLoading = () => (
  <Loading>
    <div className="mb-loading">
      <Rows />
    </div>
  </Loading>
)

/** A heading and the people below it, while the page or its answer comes. */
export function MembersLoading({ quiet = false }: { quiet?: boolean }) {
  return (
    <Loading quiet={quiet}>
      <div className="mb-loading">
        <Skeleton kind="title" />
        <Rows />
      </div>
    </Loading>
  )
}

/** Offer a fresh read while the existing access reads keep trying. */
export function MembersPending() {
  const { t } = useI18n()
  const queries = useQueryClient()
  const [isSlow, setSlow] = useState(false)
  useEffect(() => {
    const timer = window.setTimeout(() => setSlow(true), OFFER_RETRY_MS)
    return () => window.clearTimeout(timer)
  }, [])
  const retry = () => {
    for (const kind of ['me', 'about', 'members']) void readAgain(queries, [kind])
  }
  if (!isSlow) return <MembersLoading />
  return (
    <div className="load-failed">
      <p role="status">{t.members.loading}</p>
      <PlainButton look="outline" onClick={retry}>{t.app.pageLoad.again}</PlainButton>
    </div>
  )
}
