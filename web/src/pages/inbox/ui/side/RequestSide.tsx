import '@/i18n/areas/openRequest'
import { Link, useNavigate } from '@tanstack/react-router'
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import type { Me } from '@/api/clientApi'
import { DraftStorageProvider, type Draft } from '@/entities/draft'
import { WhoFace } from '@/entities/participant'
import { canDecide, type DeskItem, openItems } from '@/entities/request'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { keptKey, useOutbox } from '@/entities/outbox'
import { OnDemandPart, onDemand } from '@/shared/lib/loading'
import { useSteps } from '@/shared/lib/steps'
import { printable } from '@/shared/printable'
import { isSendKey } from '@/shared/sendKey'
import { useEscape } from '@/shared/whole'
import { useTeams } from '@/entities/team'
import { teamLabelOf } from '../../model/decided'
import { sendButtonOf } from '../decide/actions'
import { ConfirmPlace } from '../decide/ConfirmPlace'
import { decideBox } from '../decide/parts'
import { useDecision } from '../decide/useDecision'
import { InboxItemSkeleton } from '../InboxSkeleton'
import { ExplanationChanged } from '../request/explanation/ExplanationChanged'
import { FirstPost } from '../request/FirstPost'
import { MissingRequest } from '../request/MissingRequest'
import type { RecoverAnswer } from '../request/ReceiptCard'
import { WhoAnswers } from '../request/RequestHead'
import { useRequestRead } from '../request/useRequestRead'
import { ViaLine, ViaMark } from '../ViaMark'
import '../request/item.css'
import './side.css'

const receiptCard = onDemand(async () => (await import('../request/ReceiptCard')).ReceiptCard)

interface Answer {
  item: DeskItem
  id: string
  choice: string | undefined
  note: string
  account: string
}

/** Whether the button stands where the open request shows it, and not above or below what is scrolled into view. */
function isInView(button: HTMLElement): boolean {
  const place = button.closest('.beside-body')?.getBoundingClientRect()
  const own = button.getBoundingClientRect()
  return place === undefined || (own.top >= place.top && own.bottom <= place.bottom)
}

/**
 * The key that sends, from anywhere in the open request; the page beside it keeps its keyboard. It presses the button that sends, so it does what that does and nothing while that cannot be
 * pressed. From outside the box, a button that is out of view is first brought there: the next press sends what the viewer then sees. What the request opens
 * elsewhere on the page, such as a question, keeps its keys: React would hand them on to here.
 */
function pressSend(event: KeyboardEvent<HTMLElement>): void {
  if (event.defaultPrevented || !isSendKey(event.nativeEvent) || !event.currentTarget.contains(event.target as Node)) return
  const button = sendButtonOf(event.currentTarget)
  if (button === null) return
  event.preventDefault()
  // A key held down repeats itself: that is no second press.
  if (event.repeat) return
  if (isInView(button) || button.closest('.inbox-box')?.contains(event.target as Node) === true) button.click()
  else button.scrollIntoView({ block: 'center' })
}

/** Only the current request's own confirmation can send a decision. */
function AnswerHere({ item, decision }: { item: DeskItem; decision: ReturnType<typeof useDecision> }) {
  const { t } = useI18n()
  const { draft, change, watching, signing, requestSend } = decision
  return (
    <OnDemandPart source={decideBox} shape={<p role="status">{t.app.loading}</p>}>
      {(DecideBox) => <DecideBox showNote item={item} draft={draft} signing={signing} isHeld={watching.isHeld} onChange={change} onSend={requestSend} />}
    </OnDemandPart>
  )
}

function RequestBody({ item, answer, decision, isCurrent, me, recover }: { item: DeskItem; answer: Omit<Answer, 'item'> | undefined; decision: ReturnType<typeof useDecision>; isCurrent: boolean; me: Me | undefined; recover: RecoverAnswer }) {
  const { t, fmt } = useI18n()
  const { request, drafter } = item
  const author = drafter?.label ?? printable(request.from)
  return (
    <div className="beside-body">
      <h2>{request.title}</h2>
      <div className="beside-from">
        <WhoFace who={{ name: author, kind: drafter?.kind }} size="xs" />
        <b>{author}</b>
        <span>{item.view.label}</span>
        <span>{fmt.isTime(request.createdAt) ? fmt.relative(request.createdAt, t.time.justNow) : t.time.unknown}</span>
        <ViaMark request={request} />
      </div>
      <ViaLine request={request} />
      <WhoAnswers item={item} />
      {decision.watching.isHeld ? <ExplanationChanged onRead={decision.watching.read} /> : null}
      <FirstPost request={request} author={author} />
      {answer !== undefined && me !== undefined ? (
        <OnDemandPart source={receiptCard} shape={null}>
          {(ReceiptCard) => <ReceiptCard me={me} id={answer.id} itemKey={item.key} choice={answer.choice} note={answer.note} teamLabel={item.view.label} onRecover={recover} />}
        </OnDemandPart>
      ) : isCurrent && canDecide(item) ? <AnswerHere item={item} decision={decision} /> : null}
    </div>
  )
}

/** Keep the page's place, including the keyboard focus of a link that opened the request. */
function usePanel(close: () => void) {
  const panel = useRef<HTMLElement>(null)
  useEscape(true, close, true)
  useLayoutEffect(() => {
    const opener = document.activeElement
    const side = panel.current
    side?.focus({ preventScroll: true })
    return () => {
      if (opener instanceof HTMLElement && side?.contains(document.activeElement)) queueMicrotask(() => opener.focus({ preventScroll: true }))
    }
  }, [])
  return panel
}

/** One request over a phone page or at its side. A link that cannot be resolved never silently opens another request. */
export default function RequestSide({ selected }: { selected: string }) {
  const { t } = useI18n()
  const words = t.openRequest
  const navigate = useNavigate()
  const steps = useSteps()
  const close = () => steps.isStep ? steps.back() : void navigate({ to: '.', search: (prev) => ({ ...prev, request: undefined }), replace: true, resetScroll: false })
  const panel = usePanel(close)
  const read = useTeams()
  const current = openItems(read.teams).find((item) => item.key === selected)
  const requestRead = useRequestRead(selected, read, current)
  const outbox = useOutbox()
  const [lastAnswer, setAnswer] = useState<Answer>()
  const remembered = lastAnswer?.item.key === selected && lastAnswer.account === read.me?.account.id ? lastAnswer : undefined
  const item = remembered?.item ?? current ?? requestRead.reported ?? requestRead.previous
  const kept = outbox.entries.find((entry) => entry.kind === 'answer' && entry.itemKey === selected && (item === undefined || keptKey(entry) === selected || item.request.options.length === 0))
  const answer = remembered ?? (kept?.kind === 'answer' ? { id: kept.id, choice: kept.chosenLabel, note: kept.text, account: kept.envelope.body.account } : undefined)
  useEffect(() => outbox.onDiscard(({ id }) => setAnswer((now) => now?.id === id ? undefined : now)), [outbox])
  const decision = useDecision(answer === undefined ? current : undefined, read.me?.account.id, (item, _draft, kept) => setAnswer({ item, id: kept.id, choice: kept.chosenLabel, note: kept.text, account: kept.envelope.body.account }))
  const recover = (key: string, draft: Draft, id: string): void => {
    decision.recoverDraft(key, draft, id)
    setAnswer(undefined)
  }
  const viewer = read.me
  const title = item?.request.title ?? kept?.itemTitle
  const keptReceipt = answer !== undefined && kept !== undefined && viewer !== undefined ? (
    <div className="beside-body">
      <h2>{kept.itemTitle}</h2>
      <OnDemandPart source={receiptCard} shape={null}>
        {(ReceiptCard) => <ReceiptCard me={viewer} id={answer.id} itemKey={selected} choice={answer.choice} note={answer.note} teamLabel={teamLabelOf(viewer, kept)} onRecover={recover} />}
      </OnDemandPart>
    </div>
  ) : undefined
  return (
    <DraftStorageProvider value={decision.draftStorage}>
      <aside className="request-side" ref={panel} tabIndex={-1} aria-label={title ?? words.request} onKeyDown={pressSend}>
        <header>
          <span>{words.request}</span>
          {current === undefined && answer === undefined ? null : <Link to="/desk" search={{ item: selected }}><Icon name="outside" />{words.openInInbox}</Link>}
          <IconButton icon="close" label={words.closeRequest} onClick={close} />
        </header>
        {item !== undefined ? <RequestBody item={item} answer={answer} decision={decision} isCurrent={current !== undefined} me={viewer} recover={recover} /> : keptReceipt ?? (requestRead.waitingForSignIn ? null : read.isLoading ? <InboxItemSkeleton /> : <MissingRequest isUnread={!requestRead.isGone} />)}
      </aside>
      {decision.confirm === null ? null : <ConfirmPlace {...decision.confirm} />}
    </DraftStorageProvider>
  )
}
