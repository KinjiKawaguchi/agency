import '@/i18n/areas/oneByOne'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { timestampOf } from '@/shared/signed-text'
import type { DecisionEntry } from '@/api/clientApi'
import type { Draft } from '@/entities/draft'
import { blockedPeople, type DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { useOutbox, type Outbox } from '@/entities/outbox'
import { printable } from '@/shared/printable'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { useToast } from '@/shared/Toasts'
import type { SignEntry } from '../../model/entries'
import { isToAnswer } from '../../model/toAnswer'
import { sendFailureText, useSendAnswer } from '../decide/useSendAnswer'
import type { PuttingOff } from '../put-off/useHold'
import { heldWords } from '../put-off/words'
import { choiceOf, standingOf, type Choice } from './choice'
import { forgetHeld, keepHeld } from './heldNote'
import { lastIn, nextAfter, openIn, queueOf, skipIn } from './queue'
import { signingNow } from './signing'
import { whileSigning } from './whileSigning'
import { AnswerCheckError } from '../decide/useCheckAnswer'
import { unsentWords } from './UnsentNotice'
import { HELD_MS, useHeldBack, type NotSent, type Sent } from './useHeldBack'

/** What came of a request that was gone through, and how many can go on for it. */
export interface Settled {
  is: 'decided' | 'putOff' | 'inTalk'
  freed: number
  /** The answer’s receipt, absent for actions that do not use the outbox. */
  answerId?: string | null
}

export interface RunResult {
  is: Settled['is'] | 'waiting' | 'failed' | 'unknown'
  freed: number
}

type Outcome = DecisionEntry['state']['kind'] | 'unknown'
type Outcomes = ReadonlyMap<string, Outcome>

/** Where the log says a decision ended: a refused one of which nobody can know if it took effect is apart. */
const outcomeOf = ({ state }: DecisionEntry): Outcome => (state.kind === 'refused' && isOutcomeUnknown(state.code) ? 'unknown' : state.kind)

function useAnswerOutcomes(settled: ReadonlyMap<string, Settled>, outbox: Outbox): Outcomes {
  const [remembered, setRemembered] = useState<Outcomes>(() => new Map())
  const running = new Set([...settled.values()].map((entry) => entry.answerId))
  const observed = outbox.decisions.filter((entry) => running.has(entry.id) && entry.state.kind !== 'queued' && remembered.get(entry.id) !== outcomeOf(entry))
  if (observed.length === 0) return remembered
  // The log shows its newest decisions. Keep a resolved outcome for the rest of this run.
  const next = new Map([...remembered, ...observed.map((entry) => [entry.id, outcomeOf(entry)] as const)])
  setRemembered(next)
  return next
}

function resultOf(settled: Settled, outbox: Outbox, outcomes: Outcomes): RunResult {
  const { answerId } = settled
  if (answerId === undefined) return settled
  const logged = answerId === null ? undefined : outcomes.get(answerId)
  const kept = outbox.entries.find((one) => one.id === answerId)
  if (logged === 'applied' || logged === 'delivered') return settled
  const hasFailed = logged === 'refused' || kept?.phase === 'failed'
  return { is: logged === 'unknown' || (hasFailed && isOutcomeUnknown(kept?.code)) ? 'unknown' : hasFailed ? 'failed' : 'waiting', freed: 0 }
}

/** What the last page stays open for: the viewer has to read it. */
const STAYS: ReadonlyArray<RunResult['is']> = ['waiting', 'failed', 'unknown']

/** What was just done, said for a while; `undo` is there where it can be taken back. */
export interface Said {
  id: number
  words: string
  undo?: () => void
}

/** How long it is said what was done, where it cannot be taken back, in ms. */
const SAID_MS = 2500

export interface RunInput {
  /** The keys of what is gone through, in the order the list showed them as it was started. */
  keys: readonly string[]
  /** Every open request, and every change that waits for a signature, as they are now. */
  items: readonly DeskItem[]
  signs: readonly SignEntry[]
  draftOf: (key: string) => Draft
  onDraft: (key: string, change: Partial<Draft>) => void
  /** Told of a request whose answer was signed: its draft is no longer needed. */
  onSent: (key: string, draft: Draft) => void
}

export interface Run {
  /** The key of the one that is open; none once nothing waits. */
  open: string | undefined
  /** The key of the one that was last taken back, until one is left for last. */
  takenBack: string | undefined
  total: number
  settled: ReadonlyMap<string, Settled>
  results: readonly RunResult[]
  /** The newest answer that can still be taken back. */
  held: Choice | undefined
  said: Said | undefined
  failed: ({ choice: Choice } & NotSent) | undefined
  /** Nothing waits, and nothing that was done is still on its way or can be taken back. */
  isOver: boolean
  answer: (item: DeskItem, draft: Draft) => void
  comment: (item: DeskItem, shownText?: string) => void
  putOff: (item: DeskItem, until: Date | undefined, asked: PuttingOff) => void
  approved: (entry: SignEntry) => void
  /** Leaves the open one for last; none where no other waits. */
  skip: (() => void) | undefined
  undo: () => void
  cancelPending: () => readonly string[]
  again: () => void
}

type Say = (words: string, undo?: () => void) => number
/** Ends what is said, or, given its number, only that. */
type SayNothing = (id?: number) => void

/** What was done, kept for as long as it is said. */
function useSaid(): [Said | undefined, Say, SayNothing] {
  const [said, setSaid] = useState<Said>()
  useEffect(() => {
    if (said === undefined) return undefined
    const timer = setTimeout(() => setSaid(undefined), said.undo === undefined ? SAID_MS : HELD_MS)
    return () => clearTimeout(timer)
  }, [said])
  const count = useRef(0)
  const say = useCallback((words: string, undo?: () => void) => {
    count.current += 1
    setSaid({ id: count.current, words, ...(undo === undefined ? {} : { undo }) })
    return count.current
  }, [])
  return [said, say, useCallback((id?: number) => setSaid((now) => (id === undefined || now?.id === id ? undefined : now)), [])]
}

/** Which one is open, and what became of the others. */
function useOrder({ keys, items, signs }: Pick<RunInput, 'keys' | 'items' | 'signs'>) {
  const [queue, setQueue] = useState(() => queueOf(keys))
  const [settled, setSettled] = useState<ReadonlyMap<string, Settled>>(() => new Map())
  // One that was taken back is opened again as soon as it waits: at once, or once the node has said so.
  const [wanted, setWanted] = useState<string>()
  const [takenBack, setTakenBack] = useState<string>()
  const waiting = useMemo(() => new Set([...items.filter(isToAnswer).map((item) => item.key), ...signs.map((entry) => entry.key)].filter((key) => !settled.has(key))), [items, signs, settled])
  const isWaiting = (key: string): boolean => waiting.has(key)
  if (wanted !== undefined && isWaiting(wanted)) {
    setWanted(undefined)
    setQueue({ ...queue, at: wanted })
  }
  const open = openIn(queue, isWaiting)
  // The one that is read stays open while it waits, whichever comes back before it.
  if (open !== undefined && open !== queue.at && wanted === undefined) setQueue({ ...queue, at: open })
  return {
    open,
    takenBack,
    settled,
    total: queue.order.filter((key) => settled.has(key) || isWaiting(key)).length,
    settle: (key: string, how: Settled): void => setSettled((now) => new Map([...now, [key, how]])),
    unsettle: (key: string): void => setSettled((now) => new Map([...now].filter(([one]) => one !== key))),
    /** It waits again after the others, where `how` is still what came of it: it may have been taken back and answered meanwhile. */
    comeBack: (key: string, how: Settled): void => {
      setSettled((now) => new Map([...now].filter(([one, came]) => one !== key || came !== how)))
      setQueue((now) => lastIn(now, key))
    },
    reopen: (key: string): void => {
      setWanted(key)
      setTakenBack(key)
    },
    skip: nextAfter(queue.order, open, isWaiting) === undefined ? undefined : (): void => {
      setTakenBack(undefined)
      setQueue(skipIn(queue, isWaiting))
    },
  }
}

type Order = ReturnType<typeof useOrder>
type SendAnswer = ReturnType<typeof useSendAnswer>

/** Only after five seconds can an answer be signed. Check the request again against the current inbox. */
function useAnswers({ items, onSent }: RunInput, account: string, { settle, unsettle }: Order, sendAnswer: SendAnswer) {
  const { t } = useI18n()
  const words = t.oneByOne
  const toast = useToast()
  const client = useQueryClient()
  const me = meQuery(useApi()).queryKey
  /** Another account on the page is told nothing of these answers: the note keeps them for the one that gave them. */
  const isHere = (): boolean => client.getQueryData(me)?.account.id === account
  const forget = (choice: Choice): void => forgetHeld(account, titleOf(choice))

  const send = async (choice: Choice): Promise<Sent> => {
    const standing = standingOf(choice, items)
    if (standing !== 'same') {
      forget(choice)
      unsettle(choice.key)
      return { isSent: false, why: words[standing], canSendAgain: false }
    }
    try {
      const kept = await whileSigning(choice, () => sendAnswer(choice.item, choice.draft, choice.draft, { account: choice.account, canAnswer: isToAnswer }))
      settle(choice.key, { is: 'decided', freed: freedBy(choice.item), answerId: kept.id })
      forget(choice)
      onSent(choice.key, choice.draft)
      return { isSent: true }
    } catch (failure) {
      // It was not signed: the request is open still, and comes back to be answered.
      if (isHere()) forget(choice)
      unsettle(choice.key)
      return { isSent: false, why: sendFailureText(t, failure), canSendAgain: !(failure instanceof AnswerCheckError) }
    }
  }
  const onLeft = (unsent: readonly Choice[]): void => {
    if (!isHere()) return
    unsent.forEach(forget)
    toast(unsentWords(words, unsent.map(titleOf)))
  }
  const back = useHeldBack<Choice>({
    send,
    onLeft,
    onFailedAfterLeave: (choice, { why }) => {
      if (isHere()) toast(words.failedAfterLeave(titleOf(choice), why), 'error')
    },
  })
  const { held, sending } = back
  useLayoutEffect(() => keepHeld(account, [...held, ...signingNow().filter((one) => one.account === account)].map(titleOf)), [held, sending])
  return back
}

/** What is put off goes at once, and comes back to be answered where the node did not take it. */
function usePutOff({ settle, unsettle, comeBack, reopen }: Order, say: Say, sayNothing: SayNothing) {
  const { t, fmt } = useI18n()
  // stand-in-ok(device): how many of this page's own writes have no answer yet; no value of the node's
  const [onWay, setOnWay] = useState(0)
  const putOff: Run['putOff'] = (item, until, { isTaken, takeBack }) => {
    const how: Settled = { is: 'putOff', freed: 0 }
    settle(item.key, how)
    const saying = say(heldWords(t, fmt, until === undefined ? {} : { until: timestampOf(until) }, new Date()), () => {
      sayNothing()
      unsettle(item.key)
      reopen(item.key)
      takeBack()
    })
    setOnWay((count) => count + 1)
    void isTaken.then((wasTaken) => {
      setOnWay((count) => count - 1)
      if (wasTaken) return
      comeBack(item.key, how)
      sayNothing(saying)
    })
  }
  return { putOff, isOnWay: onWay > 0 }
}

/** A comment starts a discussion immediately. */
function useComment({ draftOf, onSent, onDraft }: RunInput, account: string, { settle }: Order, say: Say, sendAnswer: SendAnswer) {
  const { t } = useI18n()
  const toast = useToast()
  const commenting = useRef(new Set<string>())
  return async (item: DeskItem, shownText?: string): Promise<void> => {
    if (commenting.current.has(item.key)) return
    commenting.current.add(item.key)
    const saved = draftOf(item.key)
    const kept = shownText === undefined ? saved : { ...saved, text: shownText }
    if (shownText !== undefined) onDraft(item.key, { text: shownText })
    try {
      const answer = await sendAnswer(item, { ...kept, choice: null }, kept, { account })
      onSent(item.key, kept)
      settle(item.key, { is: 'inTalk', freed: 0, answerId: answer.id })
      say(t.oneByOne.commented(item.drafter?.label ?? printable(item.request.from)))
    } catch (failure) {
      toast(sendFailureText(t, failure), 'error')
    } finally {
      commenting.current.delete(item.key)
    }
  }
}

const freedBy = (item: DeskItem): number => blockedPeople(item).length

function undoLast(said: Said | undefined, back: ReturnType<typeof useAnswers>, order: Order) {
  if (said?.undo !== undefined) return said.undo()
  const taken = back.undo()
  if (taken === undefined) return
  order.unsettle(taken.key)
  order.reopen(taken.key)
}

/** The queue advances immediately. Leaving cancels every answer still within its five seconds. */
export function useRun(input: RunInput, account: string): Run {
  const { t } = useI18n()
  const outbox = useOutbox()
  const order = useOrder(input)
  const { open, takenBack, settled, total, settle, skip } = order
  const [said, say, sayNothing] = useSaid()
  const sendAnswer = useSendAnswer()
  const back = useAnswers(input, account, order, sendAnswer)
  const { held } = back
  const { putOff, isOnWay } = usePutOff(order, say, sayNothing)
  const comment = useComment(input, account, order, say, sendAnswer)
  const outcomes = useAnswerOutcomes(settled, outbox)
  const results = [...settled.values()].map((result) => resultOf(result, outbox, outcomes))
  return {
    open,
    takenBack,
    settled,
    results,
    total,
    held: held.at(-1),
    said,
    failed: back.failed,
    isOver: open === undefined && said === undefined && !isOnWay && held.length === 0 && back.sending.length === 0 && back.failed === undefined && results.every(({ is }) => !STAYS.includes(is)),
    answer: (item, draft) => {
      sayNothing()
      input.onDraft(item.key, { choice: draft.choice })
      settle(item.key, { is: 'decided', freed: freedBy(item), answerId: null })
      back.hold(choiceOf(item, draft, account))
    },
    comment: (item, shownText) => void comment(item, shownText),
    putOff,
    approved: (entry) => {
      settle(entry.key, { is: 'decided', freed: 0 })
      say(t.oneByOne.approved)
    },
    skip,
    undo: () => undoLast(said, back, order),
    cancelPending: back.cancelPending,
    again: () => {
      const choice = back.again()
      if (choice !== undefined) settle(choice.key, { is: 'decided', freed: freedBy(choice.item), answerId: null })
    },
  }
}

const titleOf = ({ item }: Choice): string => item.request.title
