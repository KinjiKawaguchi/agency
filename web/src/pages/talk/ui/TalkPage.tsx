import type { ReactNode } from 'react'
import { useParams, Link, Outlet } from '@tanstack/react-router'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { AgentList } from '@/features/conversation-list'
import { useTalkAccess, type TalkAccess } from '@/entities/conversation'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { useWhole, WholeButton } from '@/shared/whole'
import { usePlaceOf } from '../model/useWayOf'
import { Narrow } from './Narrow'
import './talkPage.css'
import '@/i18n/areas/talk'
import '@/i18n/areas/chatState'

const PHONE = '(max-width: 719px)'

const PHONE = '(max-width: 719px)'

/**
 * The talk screen: the agents one can talk to, newest conversation first. The list has the page while no conversation is open, and moves to the side of the one that is
 * opened (a phone then shows the conversation alone). The space of both is kept while the list is read or cannot be.
 */
export function TalkPage({ account }: { /** The viewer's face, which on a phone ends the heading's row: its bar of entries has no room for it. */ account?: ReactNode }) {
  const { t } = useI18n()
  const access = useTalkAccess()
  if (access.status === 'none') return <p className="empty">{t.talk.unavailable}</p>
  return <Split access={access} account={account} />
}

function Split({ access, account }: { access: Exclude<TalkAccess, { status: 'none' }>; account: ReactNode }) {
  const { t } = useI18n()
  const isOpen = useParams({ strict: false }).talkWith !== undefined
  const isPhone = useMediaQuery(PHONE)
  const { whole, toggle } = useWhole(isOpen)
  const placeOf = usePlaceOf(access.status === 'available' ? access.list.agents : undefined)
  const title = (
    <h1 className="talk-title">
      <Icon name="chat" />
      {t.talk.heading}
    </h1>
  )
  return (
    <div className="talk-split" data-open={isOpen ? '' : undefined}>
      <section className="talk-list-pane">
        <p className="sr-only">{t.talk.lead}</p>
        <AgentList access={access} placeOf={placeOf} title={title} end={isPhone ? account : null} Filter={Narrow} />
      </section>
      {isOpen ? (
        <section className="talk-detail">
          <Link className="icon-button talk-back" to="/talk" title={t.talk.back} aria-label={t.talk.back}>
            <Icon name="back" />
          </Link>
          <WholeButton className="talk-whole" isWhole={whole === 'page'} words={t.chatState.whole} onToggle={() => toggle('page')} />
          {access.status === 'available' ? <Outlet /> : access.status === 'loading' ? <Loading><Skeleton kind="title" /><Skeleton /></Loading> : null}
        </section>
      ) : null}
    </div>
  )
}
