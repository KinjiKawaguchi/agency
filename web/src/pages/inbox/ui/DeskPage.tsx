import { keptKey, useOutbox, type KeptDecision } from '@/entities/outbox'
import { useDecision } from './decide/useDecision'
import { useQueryClient } from '@tanstack/react-query'
import type { StepOptions } from '@/shared/lib/steps'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useTeams } from '@/entities/team'
import { RecoveryNotice } from '@/features/recovery'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { afterDraftSent, choiceAfterPress, DraftStorageProvider, draftOf, withDraft, type Draft } from '@/entities/draft'
import { canDecide, isWaiting, openItems, stepKey, stoppedRequestsOf, type DeskItem } from '@/entities/request'
import { actionsOf } from './decide/actions'
import { deskDocument } from './request/parts'
import type { SendPlaces } from './request/useSendPlaces'
import { useRequestAhead } from './request/useRequestAhead'
import { useRequestRead } from './request/useRequestRead'
import { NO_CONDITIONS, type Conditions } from '../model/conditions'
import { useOrgChoice } from '@/shared/orgChoice'
import { signEntryOf, type SignEntry } from '../model/entries'
import type { RunPlace } from './run/RunPlace'
import { useSigningNow } from './run/signing'
import { takeUnsent, unsentNotice } from './run/unsent'
import { rootChangesOf } from '@/entities/root-change'
import { InboxItemSkeleton, InboxPageSkeleton, PHONE } from './InboxSkeleton'
import { decidedIdOf, decidedKeyOf } from '../model/decided'
import { InboxList, InboxUnread } from './list/InboxList'
import { Sidebar, SIDEBARS, useSidebar } from '@/shared/sidebar'
import { useWhole } from '@/shared/whole'
import { useDeskKeys } from './useDeskKeys'
import { OnDemandPart } from '@/shared/lib/loading'
import './request/item.css'
import './desk.css'
import './layout.css'

interface DeskPageProps {
  /** The open item's key, kept in the address so a link opens the same document. */
  selected: string | undefined
  /** Opens a request (or a change that waits for a signature) by its key, or none: back to the list. */
  onSelect: (key: string | undefined, options?: StepOptions) => void
}

// Stryker disable next-line ArrayDeclaration: with the viewer unread the page draws only its failure or its skeleton, and no change to sign is looked up in it
const NO_SIGNS: readonly SignEntry[] = []

export function DeskPage({ selected: requested, onSelect }: DeskPageProps) {
  const read = useTeams()
  const { me, teams, isLoading, error, failing, unreadTeams, listError } = read
  const queryClient = useQueryClient()
  // Stryker disable next-line ArrayDeclaration,ObjectLiteral,StringLiteral: the query client is the same for the page's life, so a callback that depends on it is made once either way; which queries are read again (the ones with a screen, or every one kept) shows on no screen, as a kept one is read when its screen opens
  const retry = useCallback(() => void queryClient.refetchQueries({ type: 'active' }), [queryClient])
  // The orgs are chosen for the inbox and kept (`useOrgChoice`); the teams, the people, the words and the order are this page's, until it is left.
  const orgChoice = useOrgChoice(me, 'inbox')
  const [held, setHeld] = useState<Conditions>(NO_CONDITIONS)
  const conditions = useMemo<Conditions>(() => ({ ...held, places: [...orgChoice.chosen, ...held.places] }), [held, orgChoice.chosen])
  const setConditions = useCallback(
    (next: Conditions) => {
      setHeld({ ...next, places: next.places.filter((place) => place.includes('/')) })
      orgChoice.choose(next.places.filter((place) => !place.includes('/')))
    },
    // Stryker disable next-line ArrayDeclaration: the page opens once the viewer was read, so the choice's `choose` is the same for the page's life
    [orgChoice],
  )
  // Nothing is opened by itself: the list has the page until a request is picked. On a phone the two are screens of their own; wider, the picked one stands beside the list.
  const isPhone = useMediaQuery(PHONE)
  const isListAlone = requested === undefined
  useRequestAhead(!isListAlone)
  // What the address named as the page opened stands where it is: motion is for what a person opens after that.
  const [openedWith, setOpenedWith] = useState(requested)
  if (openedWith !== undefined && openedWith !== requested) setOpenedWith(undefined)
  // Opening from the list alone is a step that going back undoes; wider, opening another beside the list only replaces the entry.
  const pick = useCallback((key: string) => onSelect(key, { isStep: isPhone || isListAlone }), [onSelect, isPhone, isListAlone])
  // Stryker disable ArrayDeclaration: the list tells its order as soon as it has drawn, before a key can be pressed
  // The order the list shows the requests in; none is a list that has not drawn yet. Only a key pressed reads it, so it is held without a second draw of the page.
  const order = useRef<readonly string[]>([])
  const setOrder = useCallback((keys: readonly string[]) => {
    order.current = keys
  }, [])
  // Stryker restore ArrayDeclaration

  // What was answered one by one and is being signed is off the pile, as it is once it was signed.
  const signing = useSigningNow(me?.account.id, (item, kept) => keepAnswer(item, kept))
  const items = useMemo(() => openItems(teams).filter(({ key }) => !signing.some((one) => one.key === key)), [teams, signing])
  // Where the keys and a decision go on to: only what the list shows as given or by the filter. A request that a link names is looked up among all of them.
  const offered = useMemo(() => items.filter((item) => isWaiting(item) || (!item.isMine && conditions.hasOthers)), [items, conditions.hasOthers])
  // Where a request that was put off leads on to: the first that waits, never one that was put off too or is in talk.
  const nextWaiting = offered.find((item) => isWaiting(item) && item.key !== requested)
  const signs = useMemo(() => (me === undefined ? NO_SIGNS : rootChangesOf(me).map((change) => signEntryOf(me, change))), [me])
  // A change that waits for the root key's signature may be the open one: it is opened by its key, which no request has.
  const selectedSign = signs.find((entry) => entry.key === requested)
  // A recent decision may be the open one: it is opened by its key, which no request has.
  const decidedId = decidedIdOf(requested)
  // The key of a change to sign or of a recent decision is no request's, so none is current then.
  const outbox = useOutbox()
  const stopped = stoppedRequestsOf(read, items, outbox.entries)
  const failure = requested === undefined ? undefined : stopped.backed.get(requested)
  const failedItem = failure === undefined ? undefined : stopped.rows.find((item) => item.key === failure.itemKey)
  const [lastAnswer, setAnswer] = useState<{ item: DeskItem; id: string; choice: string | undefined; note: string; account: string }>()
  if (lastAnswer !== undefined && (lastAnswer.item.key !== requested || (me !== undefined && lastAnswer.account !== me.account.id))) setAnswer(undefined)
  const answer = lastAnswer?.item.key === requested && lastAnswer?.account === me?.account.id ? lastAnswer : undefined
  useEffect(() => outbox.onDiscard(({ id }) => setAnswer((now) => now?.id === id ? undefined : now)), [outbox])
  const listed = items.find((item) => item.key === requested)
  const requestRead = useRequestRead(requested, read, listed)
  const kept = listed === undefined && requested !== undefined ? outbox.entries.find((entry) => entry.kind === 'answer' && entry.phase !== 'failed' && entry.itemKey === requested) : undefined
  const reported = requestRead.reported
  const restored = kept?.kind === 'answer' && reported !== undefined && (keptKey(kept) === reported.key || reported.request.options.length === 0)
    ? { item: reported, id: kept.id, choice: kept.chosenLabel, note: kept.text }
    : undefined
  const signedHere = signing.find(({ key }) => key === requested)
  const shownAnswer = failure !== undefined && failedItem !== undefined ? { item: failedItem, id: failure.id, choice: failure.chosenLabel, note: failure.text } : (answer ?? restored)
  const current = shownAnswer === undefined ? listed : undefined
  const keepAnswer = (item: DeskItem, kept: KeptDecision): void => setAnswer({ item, id: kept.id, choice: kept.chosenLabel, note: kept.text, account: kept.envelope.body.account })
  const decision = useDecision(current, me?.account.id, (item, _draft, kept, asComment) => {
    if (!asComment) keepAnswer(item, kept)
  })
  const { drafts, setDrafts, draftStorage, draft, change, confirm, requestSend, watching } = decision
  const recover = (key: string, recovered: Draft, id: string): void => {
    decision.recoverDraft(key, recovered, id)
    setAnswer(undefined)
    onSelect(key.startsWith('[') ? undefined : key)
  }

  // Going through the requests one after another, over the whole window: which ones, as the list showed them, and the one that is open there.
  const [running, setRunning] = useState<{ Place: typeof RunPlace; keys: readonly string[] }>()
  const [openInRun, setOpenInRun] = useState<string>()
  // A page that was reloaded, left or given to another account while answers were held back did not send them.
  const [unsent, setUnsent] = useState<readonly string[]>()
  const account = me?.account.id
  useEffect(() => {
    if (account !== undefined) setUnsent(takeUnsent(account))
  }, [account])
  const endRun = (settled: readonly string[]): void => {
    setRunning(undefined)
    setOpenInRun(undefined)
    // The request that is open behind may have been answered there: it is no longer here to be read.
    if (requested !== undefined && settled.includes(requested)) onSelect(undefined)
  }

  // What the open request has in view of what the key would send: only a key pressed reads it.
  const sendPlaces = useRef<SendPlaces>(null)
  useDeskKeys({
    onMove: (step) => {
      // The confirmation holds the keys: the request it is about stays the open one.
      if (confirm !== null) return
      // Stryker disable next-line ConditionalExpression,EqualityOperator,ArrowFunction: the list tells its order as soon as it has drawn, so the items' own order stands in only for a key pressed before that
      const next = stepKey(order.current.length > 0 ? order.current : offered.map((item) => item.key), requested, step)
      // From the list alone the keys open a request as a press does: by a step that going back undoes.
      if (next !== undefined) onSelect(next, { isStep: isListAlone })
    },
    onPick: (position) => {
      // The confirmation says back what is about to be signed: a number key under it does not change it.
      if (confirm !== null) return
      if (current === undefined || !canDecide(current)) return
      // A request whose files are still on their way shows no options, so a number chooses none of them.
      if (sendPlaces.current === null) return
      const option = current.request.options[position - 1]
      if (option === undefined) return
      change({ choice: choiceAfterPress(draft.choice, option.key) })
    },
    onSend: () => {
      if (current === undefined || !canDecide(current) || confirm !== null || watching.isHeld) return
      // The key sends what the box's button that names it sends, and only when that button could.
      const actions = actionsOf(current, draft)
      const asComment = actions.keySends === 'comment'
      const standing = sendPlaces.current?.sendIfVisible(asComment)
      if (!(asComment ? actions.isCommentReady : actions.isPrimaryReady)) return
      // Keep the shortcut's signing notice where the visible composer has no send control.
      if (standing === 'unavailable') requestSend(asComment)
      // First bring a ready draft into view. The next press activates its own control.
      if (standing === 'hidden') sendPlaces.current?.bringIntoView(asComment)
    },
  }, running !== undefined)

  // What is open can have the whole window, which it keeps as the next one opens in its place.
  const whole = useWhole(current !== undefined || signedHere !== undefined || shownAnswer !== undefined || selectedSign !== undefined || decidedId !== undefined)
  const list = useSidebar(SIDEBARS.inbox)
  // Before the viewer is known the page keeps the frame it stood in while its files came, so that nothing moves; a failure to read them is said in its place.
  const unread = error ?? failing
  if (me === undefined) {
    if (unread === null) return <InboxPageSkeleton selected={requested} />
    if (requested !== undefined && requestRead.waitingForSignIn) return null
    // With no viewer known there is nothing to open: the failure has the page, as the list would.
    return (
      <div className="desk" data-screen={isPhone ? 'list' : 'alone'}>
        <div className="desk-pile">
          <InboxUnread error={unread} onRetry={retry} />
        </div>
      </div>
    )
  }
  const copies = teams.flatMap(({ view, source }) => (hasReplicaNotice(source) ? [{ org: view.org, team: view.team, label: view.label, source }] : []))
  const listVisible = whole.whole !== 'page' && (!isPhone || isListAlone)
  const pile = (
    <div className="desk-pile">
      <div className="inbox-stage">
        {listVisible ? <RecoveryNotice me={me} /> : null}
        {isLoading && stopped.rows.length === 0 ? <InboxUnread error={failing} onRetry={retry} /> : <InboxList me={me} items={items} stopped={stopped} selected={openInRun ?? (answer === undefined || failedItem !== undefined ? requested : decidedKeyOf(answer.id))} onStart={setRunning} onSelect={pick} conditions={conditions} onConditionsChange={setConditions} onOrder={setOrder} isLoading={isLoading} error={listError} unreadTeams={unreadTeams} copies={copies} isSeen={listVisible} onRetry={retry} />}
      </div>
    </div>
  )

  return (
    <DraftStorageProvider value={draftStorage}>
      {listVisible ? null : <RecoveryNotice me={me} />}
      <div className="desk" data-screen={isPhone ? (isListAlone ? 'list' : 'detail') : isListAlone ? 'alone' : undefined} data-still={openedWith === undefined ? undefined : ''}>
        <Sidebar sidebar={list} id="desk-list" isAlone={isListAlone}>
          {pile}
        </Sidebar>
        {isListAlone ? null : (
          <OnDemandPart source={deskDocument} shape={<InboxItemSkeleton />}>
            {(DeskDocument) => <DeskDocument me={me} current={current} signed={signedHere} answer={shownAnswer} selectedSign={selectedSign} decidedId={decidedId} teams={teams} decision={decision} conditions={conditions} onConditionsChange={setConditions} whole={whole} sendPlaces={sendPlaces} isCovered={running !== undefined} isLoading={isLoading} requestRead={requestRead} onNext={nextWaiting === undefined ? undefined : () => onSelect(nextWaiting.key)} onBack={() => onSelect(undefined)} onRecover={recover} isPhone={isPhone} />}
          </OnDemandPart>
        )}
      </div>
      {unsent === undefined || unsent.length === 0 ? null : (
        <OnDemandPart source={unsentNotice} shape={null}>
          {(UnsentNotice) => <UnsentNotice titles={unsent} />}
        </OnDemandPart>
      )}
      {running === undefined ? null : (
        <running.Place
          me={me}
          conditions={conditions}
          watches={decision.watches}
          keys={running.keys}
          items={items}
          signs={signs}
          draftOf={(key) => draftOf(drafts, key)}
          onDraft={(key, change) => setDrafts((now) => withDraft(now, key, change))}
          onSent={(key, sent) => setDrafts((now) => afterDraftSent(now, key, sent))}
          onOpen={setOpenInRun}
          onClose={endRun}
        />
      )}
    </DraftStorageProvider>
  )
}
