import '@/i18n/areas/inboxPage'
import type { TeamRequest } from '@/api/teamview'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { DeferredFramedNotice } from '@/shared/ui/deferred-framed-notice'
import { viaMarkOf } from './via'

/**
 * The mark of a request raised with an agent key, in the list and on the open request: a key and the words, never the key alone, with what they mean as the hover
 * word. Nothing for a request the node gives no `via` for. A revoked key is a struck key and its own words, in the same muted colour: it says nothing of whether the
 * request is true.
 */
export function ViaMark({ request }: { request: Pick<TeamRequest, 'via'> }) {
  const { t } = useI18n()
  const mark = viaMarkOf(request)
  if (mark === undefined) return null
  const text = t.inboxPage.via
  return (
    <span className={`inbox-via${mark === 'revokedAgentKey' ? ' is-revoked' : ''}`} title={mark === 'revokedAgentKey' ? text.revokedAgentKeyTitle : text.agentKeyTitle}>
      <Icon name={mark === 'revokedAgentKey' ? 'key-revoked' : 'key'} />
      {mark === 'revokedAgentKey' ? text.revokedAgentKey : text.agentKey}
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
