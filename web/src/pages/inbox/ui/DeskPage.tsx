import { useQueryClient } from '@tanstack/react-query'
import type { StepOptions } from '@/shared/lib/steps'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { setConfirmBefore, shouldConfirm, useConfirmBefore } from '@/features/confirm-before'
import { placeOf, requestEntryOf } from '../model/entries'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { writeFailureText } from '@/api/writeFailure'
import { CannotSignError, useSignDecision, useSigningState } from '@/device/useDecide'
import type { Messages } from '@/i18n/en'
import { useTeams } from '@/teams/useTeams'
import { requestKey } from '@/api/teams'
import { behaviorOf } from '@/outbox/kinds'
import { useOutbox } from '@/outbox/OutboxProvider'
import { useI18n } from '@/i18n'
import { RecoveryNotice } from '@/recovery/RecoveryNotice'
import { hasReplicaNotice } from '@/shared/replicaNotice'
import { useToast } from '@/shared/Toasts'
import { choiceAfterPress, draftFromKept, givenBack, draftOf, withDraft, withoutDraft, type Draft, DraftStorageProvider, useStoredDrafts } from '@/entities/draft'
import { canDecide, openItems, resolveSelection, stepKey, stepSelection, type DeskItem } from '@/entities/request'
import { actionsOf } from './decide/actions'
import { ConfirmPlace } from './decide/ConfirmPlace'
import { decidedDetail } from './request/parts'
import { explanationKey } from './request/explanation/explanationKey'
import { useExplanationWatch } from './request/explanation/useExplanationWatch'
import { useRichRequests } from './request/explanation/useRichRequests'
import { InboxItem } from './request/InboxItem'
import { sentTextOf } from '../model/placedComment'
import { SignDetail } from './request/SignDetail'
import { NO_CONDITIONS, type Conditions } from '../model/conditions'
import { useOrgChoice } from '@/shared/orgChoice'
import { signEntryOf, type SignEntry } from '../model/entries'
import { rootChangesOf } from '@/rootchange/changes'
import { InboxItemSkeleton, InboxPageSkeleton, PHONE } from './InboxSkeleton'
import { MissingRequest } from './request/MissingRequest'
import { decidedIdOf } from '../model/decided'
import { InboxList, InboxUnread } from './list/InboxList'
import { asGiven } from '@/shared/printable'
import { Sidebar, SIDEBARS, useSidebar } from '@/shared/sidebar'
import { useDeskKeys } from './useDeskKeys'
import { stopListening } from '@/shared/voice'
import { OnDemandPart } from '@/shared/lib/loading'
import './desk.css'
import './layout.css'

/** The option the draft picked, with its label as the node gave it (what is sent back is never the shown form). */
function chosenOf(item: DeskItem, draft: Draft): { choice?: string; choiceLabel?: string } {
  if (draft.choice === null) return {}
  const option = item.request.options.find((one) => one.key === draft.choice)
  // Stryker disable next-line ConditionalExpression: a draft holds a key of the request's own options (the box offers no other), so the option is always found
  const label = option === undefined ? undefined : asGiven(option, 'text')
  // Stryker disable next-line ConditionalExpression: an `undefined` label and an absent one are the same to what signs it
  return { choice: draft.choice, ...(label === undefined ? {} : { choiceLabel: label }) }
}

function sendFailureText(t: Messages, failure: unknown): string {
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.desk.paper.cannotSign.unsupported : t.desk.paper.cannotSign.prompt
  return writeFailureText(t, t.desk.paper.sendFailed, failure)
}

interface DeskPageProps {
  /** The open item's key, kept in the address so a link opens the same document. */
  selected: string | undefined
  /** Opens a request (or a change that waits for a signature) by its key, or none: back to the list. */
  onSelect: (key: string | undefined, options?: StepOptions) => void
}

// Stryker disable next-line ArrayDeclaration: with the viewer unread the page draws only its failure or its skeleton, and no change to sign is looked up in it
const NO_SIGNS: readonly SignEntry[] = []

export function DeskPage({ selected: requested, onSelect }: DeskPageProps) {
  const { t } = useI18n()
  const { me, teams, isLoading, error, failing, unreadTeams, listError } = useTeams()
  const sign = useSignDecision()
  const queryClient = useQueryClient()
  // Stryker disable next-line ArrayDeclaration,ObjectLiteral,StringLiteral: the query client is the same for the page's life, so a callback that depends on it is made once either way; which queries are read again (the ones with a screen, or every one kept) shows on no screen, as a kept one is read when its screen opens
  const retry = useCallback(() => void queryClient.refetchQueries({ type: 'active' }), [queryClient])
  const outbox = useOutbox()
  const toast = useToast()
  const [drafts, setDrafts, draftStorage] = useStoredDrafts()
  // The requests being signed at this moment: a second press on one of them does nothing. It is not drawn: signing takes a moment and holds nothing up.
  const signingNow = useRef(new Set<string>())
  const isConfirmBefore = useConfirmBefore()
  const [confirming, setConfirming] = useState<{ key: string; asComment: boolean } | null>(null)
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
  // A decision the owner gives up before the node took it comes back on the pile with what was typed.
  // Stryker disable next-line ArrayDeclaration: the outbox's `onDiscard` keeps its listeners in a ref, so the one registered first still hears every discard
  useEffect(() => outbox.onDiscard((entry) => (behaviorOf(entry).draftReturnsTo === 'desk' ? setDrafts((now) => withDraft(now, entry.itemKey, givenBack(draftOf(now, entry.itemKey), draftFromKept(entry.draft)))) : undefined)), [outbox])

  /** Opens the document; where the paper sits below the pile, brings it into view so the tap visibly does something. */
  // On a phone the list and the open request are two screens, one at a time; wider, they are side by side and a request is always open.
  const isPhone = useMediaQuery(PHONE)
  const pick = useCallback((key: string) => onSelect(key, { isStep: isPhone }), [onSelect, isPhone])
  // Stryker disable ArrayDeclaration: the list tells its order as soon as it has drawn, before a key can be pressed
  // The order the list shows the requests in; none is a list that has not drawn yet. Only a key pressed reads it, so it is held without a second draw of the page.
  const order = useRef<readonly string[]>([])
  const setOrder = useCallback((keys: readonly string[]) => {
    order.current = keys
  }, [])
  // Stryker restore ArrayDeclaration

  const items = useMemo(() => openItems(teams), [teams])
  // What the page opens by itself: only what the list shows as given or by the filter. A request that a link names is looked up among all of them.
  const offered = useMemo(() => items.filter((item) => item.isMine || conditions.hasOthers), [items, conditions.hasOthers])
  const signs = useMemo(() => (me === undefined ? NO_SIGNS : rootChangesOf(me).map((change) => signEntryOf(me, change))), [me])
  // A change that waits for the root key's signature may be the open one: it is opened by its key, which no request has.
  const selectedSign = signs.find((entry) => entry.key === requested)
  // A recent decision may be the open one: it is opened by its key, which no request has.
  const decidedId = decidedIdOf(requested)
  // The key of a change to sign or of a recent decision is no request's, so it resolves to none.
  const selectedKey = resolveSelection(requested === undefined ? offered : items, requested)
  // On a phone the first screen is the list: nothing is open in it, so no card is selected, no reply is read as it is shown, and no request is drawn behind it.
  const isListScreen = isPhone && requested === undefined
  const current = isListScreen ? undefined : items.find((item) => item.key === selectedKey)
  // The confirmation is about the open request and ends with it, whether another was opened or this one left the list: the check for a replaced explanation is the open request's.
  if (confirming !== null && confirming.key !== current?.key) setConfirming(null)
  // Stryker disable next-line StringLiteral: with no request open nothing reads the signing state, so the org it is asked for can be any
  const signing = useSigningState(current?.view.org ?? '' /* stand-in-ok(routing): which org signs for the open request; there is none when no request is open */)
  // What the owner has been shown of the open request's explanation: a replaced one is shown before they decide, and holds what sends until they have read it.
  const explanation = current?.request.explanation
  // Stryker disable next-line ConditionalExpression: the open request's own view (`InboxItem`) and its first post ask the same question of the same cache, so the answer is there whether or not this page asks
  const isRich = useRichRequests(explanation !== undefined)
  const watching = useExplanationWatch(`${current?.key}|${isRich}`, explanationKey(isRich ? explanation : undefined))
  useEffect(() => {
    // Stryker disable next-line ConditionalExpression: nothing opens the confirmation while the explanation is held, so when it turns read there is none to close
    if (watching.isHeld) setConfirming(null)
  }, [watching.isHeld])

  const send = useCallback(
    async (item: DeskItem, asComment: boolean) => {
      // Stryker disable next-line ConditionalExpression: every caller sends an item it has just checked with `canDecide`; this stops one that stopped being the viewer's while the confirmation was up
      if (!canDecide(item)) return
      // A comment decides nothing: what was picked is left out of it, and stays in the draft.
      const kept = draftOf(drafts, item.key)
      const draft = asComment ? { ...kept, choice: null } : kept
      // Stryker disable next-line all: the box's buttons and the keys send only what `actionsOf` says is ready, so nothing reaches this last guard
      const hasAnswer = draft.text.trim() !== '' || draft.choice !== null
      // Stryker disable next-line all: the box's buttons and the keys send only what `actionsOf` says is ready, so nothing reaches this last guard
      if (!hasAnswer) return toast(item.request.kind === 'pendingDecision' ? t.desk.paper.needDecision : t.desk.paper.needAnswer, 'error')
      if (signingNow.current.has(item.key)) return
      signingNow.current.add(item.key)
      try {
        const chosen = chosenOf(item, draft)
        const signed = await sign({ org: item.view.org, team: item.view.team, answerWith: item.request.answerWith, title: asGiven(item.request, 'title') ?? item.request.title, text: sentTextOf(draft), ...chosen })
        // Stryker disable next-line ConditionalExpression,OptionalChaining: a key that is not an option's finds none, as an absent key does, and a chosen key is always an option's
        const chosenLabel = chosen.choice === undefined ? undefined : item.request.options.find((one) => one.key === chosen.choice)?.text
        // The decision is signed and kept: the request leaves the pile and the next one is open at once, and it is sent in the background.
        outbox.enqueue({
          kind: 'answer',
          id: signed.envelope.body.id,
          org: item.view.org,
          team: item.view.team,
          itemKey: requestKey(item.view, item.request),
          itemTitle: item.request.title,
          // Stryker disable next-line ConditionalExpression: a key with no value and no key read the same, as the entry is kept as JSON
          ...(chosenLabel === undefined ? {} : { chosenLabel }),
          text: sentTextOf(draft),
          draft: kept,
          envelope: signed.envelope,
          title: signed.title,
          // Stryker disable next-line ConditionalExpression: a key with no value and no key read the same, as the entry is kept as JSON
          ...(signed.choiceLabel === undefined ? {} : { choiceLabel: signed.choiceLabel }),
          createdAt: new Date().toISOString(),
          attempts: 0,
          phase: 'sending',
        })
        setDrafts((current) => withoutDraft(current, item.key))
        // On a phone the list is where a decision goes back to; wider, the next request opens at once.
        if (isPhone) onSelect(undefined)
        else {
          const after = stepSelection(offered, item.key, 1)
          const next = after !== item.key ? after : stepSelection(offered, item.key, -1)
          // After the last one nothing is named any more: the key of what was just decided would be said not to be there.
          onSelect(next === item.key ? undefined : next)
        }
      } catch (failure) {
        toast(sendFailureText(t, failure), 'error')
      } finally {
        signingNow.current.delete(item.key)
      }
    },
    [drafts, isPhone, offered, onSelect, outbox, sign, t, toast],
  )

  /** What pressing the button to decide does: asks first while the confirmation is on, and signs and sends at once when it is off. A comment decides nothing and is sent at once. */
  const requestSend = (item: DeskItem, asComment: boolean): void => {
    // What is sent, or confirmed before it is, is what the field holds now: a voice still listening (the keys send from anywhere) stops and drops what is not finished.
    stopListening()
    // A replaced explanation holds what sends until it is read.
    if (watching.isHeld) return
    // A comment decides nothing and is sent at once; the first send after a replaced explanation was read is confirmed whatever the setting says.
    if (!shouldConfirm(isConfirmBefore && !asComment, watching.isConfirmationForced)) return void send(item, asComment)
    watching.confirmationAsked()
    setConfirming({ key: item.key, asComment })
  }

  useDeskKeys({
    onMove: (step) => {
      // The confirmation holds the keys: the request it is about stays the open one.
      if (confirming !== null) return
      // The list screen of a phone has no request open, though `selectedKey` falls back to the first.
      // Stryker disable next-line ConditionalExpression,EqualityOperator,ArrowFunction: the list tells its order as soon as it has drawn, so the items' own order stands in only for a key pressed before that
      const next = stepKey(order.current.length > 0 ? order.current : offered.map((item) => item.key), isListScreen ? undefined : selectedKey, step)
      if (next !== undefined) onSelect(next)
    },
    onPick: (position) => {
      // The confirmation says back what is about to be signed: a number key under it does not change it.
      if (confirming !== null) return
      if (current === undefined || !canDecide(current)) return
      const option = current.request.options[position - 1]
      if (option === undefined) return
      setDrafts((now) => withDraft(now, current.key, { choice: choiceAfterPress(draftOf(now, current.key).choice, option.key) }))
    },
    onSend: () => {
      if (current === undefined || !canDecide(current) || confirming !== null) return
      // The key sends what the box's button that names it sends, and only when that button could.
      const actions = actionsOf(current, draftOf(drafts, current.key))
      const asComment = actions.keySends === 'comment'
      if (asComment ? actions.isCommentReady : actions.isPrimaryReady) requestSend(current, asComment)
    },
  })

  const list = useSidebar(SIDEBARS.inbox)
  // The list is hidden only beside an open request: on a phone it is a screen of its own.
  const isListHidden = list.isHidden && !isPhone
  const isConfirmingComment = confirming?.asComment === true
  // A request that is named and is not on the desk is not replaced by another: it is waited for while a team is still being read, and then it is said that it is not there.
  // Read only where no request, change or decision is drawn (the list screen of a phone names nothing).
  const isNamed = requested !== undefined
  const isWaiting = isLoading && (items.length === 0 || isNamed)
  const openPlace = isWaiting ? <InboxItemSkeleton /> : isNamed ? <MissingRequest isUnread={unreadTeams.length > 0} onBack={isPhone ? () => onSelect(undefined) : undefined} /> : null
  // Before the viewer is known the page keeps the frame it stood in while its files came, so that nothing moves; a failure to read them is said in its place.
  const unread = error ?? failing
  if (me === undefined) return unread === null ? <InboxPageSkeleton selected={requested} /> : <InboxUnread error={unread} onRetry={retry} />
  const copies = teams.flatMap(({ view, source }) => (hasReplicaNotice(source) ? [{ org: view.org, team: view.team, label: view.label, source }] : []))
  const pile = (
    <div className="desk-pile">
      {isLoading && items.length === 0 ? <InboxUnread error={failing} onRetry={retry} /> : <InboxList me={me} items={items} selected={isListScreen ? undefined : (selectedSign?.key ?? (decidedId === undefined ? selectedKey : requested))} onSelect={pick} conditions={conditions} onConditionsChange={setConditions} onOrder={setOrder} isLoading={isLoading} error={listError} unreadTeams={unreadTeams} copies={copies} isSeen={!isPhone || requested === undefined} onRetry={retry} fold={isPhone ? undefined : { isFolded: isListHidden, onFold: list.setHidden }} />}
    </div>
  )

  return (
    <DraftStorageProvider value={draftStorage}>
      <RecoveryNotice me={me} />
      <div className="desk" data-screen={isPhone ? (requested === undefined ? 'list' : 'detail') : undefined} data-list={isListHidden ? 'hidden' : undefined}>
        <Sidebar sidebar={list} id="desk-list" folded={pile} hasOwnHide>
          {pile}
        </Sidebar>
        {selectedSign !== undefined ? (
          <SignDetail key={selectedSign.key} me={me} entry={selectedSign} />
        ) : decidedId !== undefined && !isListScreen ? (
          <OnDemandPart source={decidedDetail} shape={<InboxItemSkeleton />}>
            {(DecidedDetail) => <DecidedDetail key={decidedId} me={me} id={decidedId} views={teams.map((team) => team.view)} onBack={isPhone ? () => onSelect(undefined) : undefined} />}
          </OnDemandPart>
        ) : current === undefined ? (
          openPlace
        ) : (
          <InboxItem
            key={current.key}
            me={me}
            item={current}
            draft={draftOf(drafts, current.key)}
            signing={signing}
            conditions={conditions}
            onConditionsChange={setConditions}
            onChange={(change: Partial<Draft>) => setDrafts((now) => withDraft(now, current.key, change))}
            onSend={(asComment) => requestSend(current, asComment)}
            isHeld={watching.isHeld}
            onReadExplanation={watching.read}
            onBack={isPhone ? () => onSelect(undefined) : undefined}
          />
        )}
      </div>
      {confirming === null || current === undefined ? null : (
        <ConfirmPlace
          item={current}
          draft={isConfirmingComment ? { ...draftOf(drafts, current.key), choice: null } : draftOf(drafts, current.key)}
          place={placeOf(requestEntryOf(me, current), me.orgs.length > 1)}
          onCancel={() => setConfirming(null)}
          onSend={(skipNext) => {
            setConfirming(null)
            // An explanation replaced while the confirmation was up is not signed on: the dialog closes and the note is what is left.
            // Stryker disable next-line ConditionalExpression: the effect above closes the confirmation as the explanation turns held, so its button is not pressed then; this line is the stop if it were
            if (watching.isHeld) return
            if (skipNext) setConfirmBefore(false)
            void send(current, isConfirmingComment)
          }}
        />
      )}
    </DraftStorageProvider>
  )
}
