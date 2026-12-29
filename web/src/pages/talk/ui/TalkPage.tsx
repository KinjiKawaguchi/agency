import { useParams, Link, Outlet } from '@tanstack/react-router'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { AgentList } from '@/features/conversation-list'
import { useTalkAccess, type TalkAccess } from '@/entities/conversation'
import { useWayOf } from '../model/useWayOf'
import './talkPage.css'
import '@/i18n/areas/talk'

/**
 * The talk screen: the agents one can talk to, newest conversation first. The list has the page while no conversation is open, and moves to the side of the one that is
 * opened (a phone then shows the conversation alone). The space of both is kept while the list is read or cannot be.
 */
export function TalkPage() {
  const { t } = useI18n()
  const access = useTalkAccess()
  if (access.status === 'none') return <p className="empty">{t.talk.unavailable}</p>
  return <Split access={access} />
}

function Split({ access }: { access: Exclude<TalkAccess, { status: 'none' }> }) {
  const { t } = useI18n()
  const isOpen = useParams({ strict: false }).talkWith !== undefined
  const wayOf = useWayOf(access.status === 'available' ? access.list.agents : undefined)
  return (
    <div className="talk-split" data-open={isOpen ? '' : undefined}>
      <section className="talk-list-pane">
        <h1 className="talk-title">
          <Icon name="chat" />
          {t.talk.heading}
        </h1>
        <p className="sr-only">{t.talk.lead}</p>
        <AgentList access={access} wayOf={wayOf} />
      </section>
      {isOpen ? (
        <section className="talk-detail">
          <Link className="icon-button talk-back" to="/talk" title={t.talk.back} aria-label={t.talk.back}>
            <Icon name="back" />
          </Link>
          {access.status === 'available' ? <Outlet /> : access.status === 'loading' ? <Loading><Skeleton kind="title" /><Skeleton /></Loading> : null}
        </section>
      ) : null}
    </div>
  )
}
