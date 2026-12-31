import '@/i18n/areas/chatState'
import { Link } from '@tanstack/react-router'
import { MISSING_ORGS_ID } from '@/shared/missingOrgs'
import { useI18n } from '@/i18n'
import { plainLook, PlainButton } from '@/shared/ui/plain-button'
import { NotGone } from '../Said'
import { SendAgain, useMessageSending } from '../Sending'
import type { Refusal } from '../../model/refusalOf'
import '@/i18n/areas/talkRefusal'

interface Props {
  announce: boolean
  refusal: Refusal
  state: 'expired' | 'refused'
  text: string
  onWriteAgain: () => void
}

function NextStep({ refusal, text, onWriteAgain }: Props) {
  const { t } = useI18n()
  const { note } = useMessageSending()
  if (refusal.kind === 'agentGone' || refusal.kind === 'custody' || refusal.kind === 'ownerOnly') return null
  if (refusal.kind === 'runtime' && 'reason' in refusal && refusal.reason === 'device') {
    return <Link className={plainLook('outline')} to="/settings" search={{ item: 'browsers' }} hash={MISSING_ORGS_ID}>{t.chatState.registerAgain}</Link>
  }
  if (refusal.kind === 'expired') {
    return <PlainButton look="outline" disabled={note?.kind === 'off' || note?.kind === 'takes'} onClick={onWriteAgain}>{t.talkRefusal.writeAgain}</PlainButton>
  }
  return <SendAgain text={text} />
}

function useRefusalSentence(refusal: Refusal): string {
  const { t } = useI18n()
  const words = t.talkRefusal
  if (refusal.kind === 'agentGone') return words.agentGone
  if (refusal.kind === 'custody') return `${words.custodySheet.why} ${words.custodySheet.keep}`
  if (refusal.kind !== 'runtime' || !('reason' in refusal)) return words.lines[refusal.kind]
  if (refusal.reason === 'device') return t.chatState.registrationFailed
  if (refusal.reason === 'signature') return t.chatState.signatureNotVerified
  return words.lines.node
}

/** A node-held message stays in the thread. The next step never discards it. */
export function RefusalLine(props: Props) {
  const { t } = useI18n()
  const sentence = useRefusalSentence(props.refusal)
  return (
    <div className="talk-refusal">
      <NotGone announce={props.announce} state={props.state} what={t.chatState.notDelivered}>{sentence}</NotGone>
      <NextStep {...props} />
    </div>
  )
}
