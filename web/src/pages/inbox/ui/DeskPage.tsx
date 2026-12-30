import { useOutbox } from '@/outbox/OutboxProvider'
import { useDecision } from './decide/useDecision'
import { useQueryClient } from '@tanstack/react-query'
import type { StepOptions } from '@/shared/lib/steps'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useTeams } from '@/teams/useTeams'
import { RecoveryNotice } from '@/recovery/RecoveryNotice'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { choiceAfterPress, DraftStorageProvider, draftOf, withDraft, withoutDraft } from '@/entities/draft'
import { canDecide, isWaiting, openItems, stepKey, type DeskItem } from '@/entities/request'
import { actionsOf } from './decide/actions'
import { decidedDetail, openRequest, receipt, signDetail } from './request/parts'
import type { SendPlaces } from './request/useSendPlaces'
import { useRequestAhead } from './request/useRequestAhead'
import { NO_CONDITIONS, type Conditions } from '../model/conditions'
import { useOrgChoice } from '@/shared/orgChoice'
import { signEntryOf, type SignEntry } from '../model/entries'
import type { RunPlace } from './run/RunPlace'
import { takeUnsent, unsentNotice } from './run/unsent'
import { rootChangesOf } from '@/rootchange/changes'
import { InboxItemSkeleton, InboxPageSkeleton, PHONE } from './InboxSkeleton'
import { MissingRequest } from './request/MissingRequest'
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
  const { me, teams, isLoading, error, failing, unreadTeams, listError } = useTeams()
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

  const items = useMemo(() => openItems(teams), [teams])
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
  const [answer, setAnswer] = useState<{ item: DeskItem; id: string; choice: string | undefined; note: string }>()
  if (answer !== undefined && answer.item.key !== requested) setAnswer(undefined)
  useEffect(() => outbox.onDiscard(({ id }) => setAnswer((now) => now?.id === id ? undefined : now)), [outbox])
  const current = answer === undefined ? items.find((item) => item.key === requested) : undefined
  const { drafts, setDrafts, draftStorage, draft, change, confirm, requestSend, watching, signing } = useDecision(current, (item, _draft, kept, asComment) => {
    if (!asComment) setAnswer({ item, id: kept.id, choice: kept.chosenLabel, note: kept.text })
  })

  // Going through the requests one after another, over the whole window: which ones, as the list showed them, and the one that is open there.
  const [running, setRunning] = useState<{ Place: typeof RunPlace; keys: readonly string[] }>()
  const [openInRun, setOpenInRun] = useState<string>()
  // A page that was reloaded or left while answers were held back did not send them.
  const [unsent, setUnsent] = useState<readonly string[]>()
  useEffect(() => setUnsent(takeUnsent()), [])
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
      if (current === undefined || !canDecide(current) || confirm !== null) return
      // The key sends what the box's button that names it sends, and only when that button could.
      const actions = actionsOf(current, draft)
      const asComment = actions.keySends === 'comment'
      if (!(asComment ? actions.isCommentReady : actions.isPrimaryReady)) return
      // What is not in view is not sent: the press opens the place that holds it, and the next one sends. While the explanation is held nothing sends, and nothing opens over the note that says so.
      if (!watching.isHeld && sendPlaces.current?.bringIntoView(asComment) !== true) return
      requestSend(asComment)
    },
  }, running !== undefined)

  // What is open can have the whole window, which it keeps as the next one opens in its place.
  const whole = useWhole(current !== undefined || answer !== undefined || selectedSign !== undefined || decidedId !== undefined)
  const list = useSidebar(SIDEBARS.inbox)
  // The list is hidden only beside an open request: alone it is the page, and on a phone it is a screen of its own.
  const isListHidden = list.isHidden && !isPhone && !isListAlone
  // A request that is named and is not on the desk is not replaced by another: it is waited for while a team is still being read, and then it is said that it is not there.
  // Read only where no request, change or decision is drawn.
  const openPlace = isListAlone ? null : isLoading ? <InboxItemSkeleton /> : <MissingRequest isUnread={unreadTeams.length > 0} onBack={() => onSelect(undefined)} />
  // Before the viewer is known the page keeps the frame it stood in while its files came, so that nothing moves; a failure to read them is said in its place.
  const unread = error ?? failing
  if (me === undefined) {
    if (unread === null) return <InboxPageSkeleton selected={requested} />
    // With no viewer known there is nothing to open: the failure has the page, as the list would.
    return (
      <div className="desk" data-screen={isPhone ? 'list' : 'alone'}>
        <div className="desk-pile">
          <InboxUnread error={unread} onRetry={retry} isNoneOpen />
        </div>
      </div>
    )
  }
  const copies = teams.flatMap(({ view, source }) => (hasReplicaNotice(source) ? [{ org: view.org, team: view.team, label: view.label, source }] : []))
  const listVisible = !isListHidden && (!isPhone || isListAlone)
  const pile = (
    <div className="desk-pile">
      <div className="inbox-stage">
        {listVisible ? <RecoveryNotice me={me} /> : null}
        {isLoading && items.length === 0 ? <InboxUnread error={failing} onRetry={retry} isNoneOpen={isListAlone} /> : <InboxList me={me} items={items} selected={openInRun ?? (answer === undefined ? requested : decidedKeyOf(answer.id))} onStart={setRunning} onSelect={pick} conditions={conditions} onConditionsChange={setConditions} onOrder={setOrder} isLoading={isLoading} error={listError} unreadTeams={unreadTeams} copies={copies} isSeen={!isPhone || requested === undefined} onRetry={retry} fold={isPhone || isListAlone ? undefined : { isFolded: isListHidden, onFold: list.setHidden }} />}
      </div>
    </div>
  )

  return (
    <DraftStorageProvider value={draftStorage}>
      {listVisible ? null : <RecoveryNotice me={me} />}
      <div className="desk" data-screen={isPhone ? (isListAlone ? 'list' : 'detail') : isListAlone ? 'alone' : undefined} data-list={isListHidden ? 'hidden' : undefined} data-still={openedWith === undefined ? undefined : ''}>
        <Sidebar sidebar={isListAlone ? { ...list, isHidden: false } : list} id="desk-list" folded={pile} hasOwnHide>
          {pile}
        </Sidebar>
        {selectedSign !== undefined ? (
          <OnDemandPart key="sign" source={signDetail} shape={<InboxItemSkeleton />}>
            {(SignDetail) => <SignDetail key={selectedSign.key} me={me} entry={selectedSign} whole={whole} onBack={isPhone ? () => onSelect(undefined) : undefined} />}
          </OnDemandPart>
        ) : decidedId !== undefined ? (
          <OnDemandPart key="decided" source={decidedDetail} shape={<InboxItemSkeleton />}>
            {(DecidedDetail) => <DecidedDetail key={decidedId} me={me} id={decidedId} views={teams.map((team) => team.view)} whole={whole} onBack={isPhone ? () => onSelect(undefined) : undefined} />}
          </OnDemandPart>
        ) : answer !== undefined ? (
          <OnDemandPart key="receipt" source={receipt} shape={<InboxItemSkeleton />}>
            {(Receipt) => <Receipt {...answer} me={me} whole={whole} onNext={nextWaiting === undefined ? undefined : () => onSelect(nextWaiting.key)} onBack={isPhone ? () => onSelect(undefined) : undefined} />}
          </OnDemandPart>
        ) : current === undefined ? (
          openPlace
        ) : (
          <OnDemandPart key="request" source={openRequest} shape={<InboxItemSkeleton />}>
            {(InboxItem) => (
              <InboxItem
                key={current.key}
                me={me}
                item={current}
                draft={draft}
                confirm={confirm}
                signing={signing}
                conditions={conditions}
                onConditionsChange={setConditions}
                onChange={change}
                onSend={requestSend}
                isHeld={watching.isHeld}
                onReadExplanation={watching.read}
                whole={whole}
                sendPlaces={sendPlaces}
                isCovered={running !== undefined}
                onNext={nextWaiting === undefined ? undefined : () => onSelect(nextWaiting.key)}
                onBack={isPhone ? () => onSelect(undefined) : undefined}
              />
            )}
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
          keys={running.keys}
          items={items}
          signs={signs}
          draftOf={(key) => draftOf(drafts, key)}
          onDraft={(key, change) => setDrafts((now) => withDraft(now, key, change))}
          onSent={(key) => setDrafts((now) => withoutDraft(now, key))}
          onOpen={setOpenInRun}
          onClose={endRun}
        />
      )}
    </DraftStorageProvider>
  )
}
