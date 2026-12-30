import '@/i18n/areas/inboxPage'
import type { TeamRequest } from '@/api/teamview'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { DeferredFramedNotice } from '@/shared/ui/deferred-framed-notice'
import { viaMarkOf } from './via'

/**
 * The mark of a request raised with an agent key. The title describes it, and the name is available where the head only has room for a revoked key's icon.
 * Nothing for a request the node gives no `via` for.
 */
export function ViaMark({ request }: { request: Pick<TeamRequest, 'via'> }) {
  const { t } = useI18n()
  const mark = viaMarkOf(request)
  if (mark === undefined) return null
  const text = t.inboxPage.via
  const isRevoked = mark === 'revokedAgentKey'
  const name = isRevoked ? text.revokedAgentKey : text.agentKey
  return (
    <span role="img" aria-label={name} className={`inbox-via${isRevoked ? ' is-revoked' : ''}`} title={isRevoked ? text.revokedAgentKeyTitle : text.agentKeyTitle}>
      <Icon name={isRevoked ? 'key-revoked' : 'key'} />
      {name}
    </span>
  )
}

/** What the mark means, as a line of the open request, where there is room for it. Nothing for a request with no `via`. */
export function ViaLine({ request }: { request: Pick<TeamRequest, 'via'> }) {
  const { t } = useI18n()
  const mark = viaMarkOf(request)
  if (mark === undefined) return null
  const text = t.inboxPage.via
  if (mark === 'revokedAgentKey') {
    return <DeferredFramedNotice title={text.senderUnverified} reason={text.revokedAgentKeyTitle}><p>{text.checkBeforeDeciding}</p></DeferredFramedNotice>
  }
  return <p className="inbox-item-meta">{text.agentKeyTitle}</p>
}
