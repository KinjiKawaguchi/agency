import { useRouterState } from '@tanstack/react-router'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { lazyPage } from '@/shared/lib/lazyPage'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { MenuPages, OpenPage, type MenuPagesProps } from '@/widgets/page-rows'
import { useEndOfApprovals, WhoWaited } from './approvals/useEndOfApprovals'
import { useOrgPages } from './useOrgPages'
import { usePageSwitch } from './usePageSwitch'
import '@/i18n/areas/core'

const MembersPending = lazyPage(() => import('./members/MembersLoading').then(({ MembersPending }) => ({ default: MembersPending })))

interface OrgPagesProps {
  /** The page the address names. */
  page: string
  /** The org the address names, if any: where a page that shows one org begins. */
  org: string | undefined
  /** The chart, for a viewer who does not have the page. */
  children: ReactNode
}

/** One page of the organization: its people, those who wait to join, the history of its definition, its plugins or its recovery key. */
export function OrgPages({ page, org, children }: OrgPagesProps) {
  const { t } = useI18n()
  const { pages, marks, open, context, claims } = useOrgPages(page, org)
  const waited = useEndOfApprovals({ page, org, open: typeof open === 'string' ? open : open.id, claims })
  const { name, list } = usePageSwitch(pages, marks)
  if (open === 'chart') return children
  return (
    <section className="org-page" aria-label={t.nav.organization}>
      <h1 className="sr-only">{t.nav.organization}</h1>
      {open === 'loading' ? page === 'members' ? (
        <MembersPending key={org} />
      ) : (
        <Loading>
          <Skeleton kind="title" />
          <Skeleton />
        </Loading>
      ) : (
        <WhoWaited value={waited}>
          <OpenPage key={open.id} row={open} context={context} heading={name} />
          {list}
        </WhoWaited>
      )}
    </section>
  )
}

/** The way from the chart to the other pages, where the main menu does not show them. */
export function OrgHead({ account }: { account?: ReactNode }) {
  const { pages, marks } = useOrgPages(undefined)
  const { name, list } = usePageSwitch(pages, marks)
  const chart = pages.find((page) => page.id === 'chart')
  if (chart === undefined) return null
  return (
    <div className="org-head">
      {name ?? <h2 className="org-page-word"><Icon name={chart.icon} />{chart.title}</h2>}
      {account}
      {list}
    </div>
  )
}

/** The pages of the organization, under their entry in the main menu. */
export function OrgMenu(menu: MenuPagesProps) {
  const selected = useRouterState({ select: (state) => (state.location.search as { page?: unknown }).page })
  const { pages, marks } = useOrgPages(selected)
  return <MenuPages {...menu} pages={pages} marks={marks} />
}
