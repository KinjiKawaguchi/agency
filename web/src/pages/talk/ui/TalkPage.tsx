import { useParams, Link, Outlet } from '@tanstack/react-router'
import { useI18n } from '@/i18n'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { AgentList } from '@/features/conversation-list'
import { useTalkAccess, type TalkAccess } from '@/entities/conversation'
import './talkPage.css'
import '@/i18n/areas/talk'

/**
 * The talk screen: the agents one can talk to, newest conversation first, as the list beside the open conversation (a phone shows one of the two: the list, and the
 * conversation once one is open). The space of both is kept while the list is read or cannot be, and what stands in each says only what is known: nothing asks to
 * choose before the agents are known.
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
  // Nothing is offered to choose from a list that has no agent, that is being read, or that was not read.
  const hasAgents = access.status === 'available' && access.list.agents.length > 0
  return (
    <div className="talk-split" data-open={isOpen ? '' : undefined}>
      <h1 className="sr-only">{t.talk.title}</h1>
      <p className="sr-only">{t.talk.lead}</p>
      <section className="talk-list-pane">
        <AgentList access={access} />
      </section>
      <section className="talk-detail">
        {isOpen ? (
          <>
            <Link className="talk-back" to="/talk">
              <span aria-hidden="true">‹ </span>
              {t.talk.back}
            </Link>
            {access.status === 'available' ? <Outlet /> : access.status === 'loading' ? <Loading><Skeleton kind="title" /><Skeleton /></Loading> : null}
          </>
        ) : hasAgents ? (
          <p className="muted talk-choose">{t.talk.choose}</p>
        ) : null}
      </section>
    </div>
  )
}
