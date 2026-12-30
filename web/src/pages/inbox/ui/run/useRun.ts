import '@/i18n/areas/oneByOne'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { timestampOf } from '@/device/time'
import type { Draft } from '@/entities/draft'
import { blockedPeople, type DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { useToast } from '@/shared/Toasts'
import type { SignEntry } from '../../model/entries'
import { isToAnswer } from '../../model/toAnswer'
import { sendFailureText, useSendAnswer } from '../decide/useSendAnswer'
import { heldWords } from '../put-off/words'
import { choiceOf, standingOf, type Choice } from './choice'
import { nextAfter, openIn, queueOf, skipIn } from './queue'
import { keepHeld } from './unsent'
import { unsentWords } from './UnsentNotice'
import { HELD_MS, useHeldBack, type NotSent, type Sent } from './useHeldBack'

/** What came of a request that was gone through, and how many can go on for it. */
export interface Settled {
  is: 'decided' | 'putOff' | 'inTalk'
  freed: number
}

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
  onSent: (key: string) => void
}

export interface Run {
  /** The key of the one that is open; none once nothing waits. */
  open: string | undefined
  total: number
  settled: ReadonlyMap<string, Settled>
  /** The newest answer that can still be taken back. */
  held: Choice | undefined
  said: Said | undefined
  failed: ({ choice: Choice } & NotSent) | undefined
  /** Nothing waits, and nothing that was done is still on its way or can be taken back. */
  isOver: boolean
  answer: (item: DeskItem, draft: Draft) => void
  comment: (item: DeskItem, shownText?: string) => void
  putOff: (item: DeskItem, until: Date | undefined, takeBack: () => void) => void
  approved: (entry: SignEntry) => void
  /** Leaves the open one for last; none where no other waits. */
  skip: (() => void) | undefined
  undo: () => void
  cancelPending: () => readonly string[]
  again: () => void
}

/** What was done, kept for as long as it is said. */
function useSaid(): [Said | undefined, (words: string, undo?: () => void) => void, () => void] {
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
  }, [])
  return [said, say, useCallback(() => setSaid(undefined), [])]
}

/** Which one is open, and what became of the others. */
function useOrder({ keys, items, signs }: Pick<RunInput, 'keys' | 'items' | 'signs'>) {
  const [queue, setQueue] = useState(() => queueOf(keys))
  const [settled, setSettled] = useState<ReadonlyMap<string, Settled>>(() => new Map())
  // One that was taken back is opened again as soon as it waits: at once, or once the node has said so.
  const [wanted, setWanted] = useState<string>()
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
    settled,
    total: queue.order.filter((key) => settled.has(key) || isWaiting(key)).length,
    settle: (key: string, how: Settled): void => setSettled((now) => new Map([...now, [key, how]])),
    unsettle: (key: string): void => setSettled((now) => new Map([...now].filter(([one]) => one !== key))),
    reopen: setWanted,
    skip: nextAfter(queue.order, open, isWaiting) === undefined ? undefined : (): void => setQueue(skipIn(queue, isWaiting)),
  }
}

type Order = ReturnType<typeof useOrder>
type SendAnswer = ReturnType<typeof useSendAnswer>

/** Only after five seconds can an answer be signed. Check the request again against the current inbox. */
function useAnswers({ items, onSent }: RunInput, { unsettle }: Order, sendAnswer: SendAnswer) {
  const { t } = useI18n()
  const words = t.oneByOne
  const toast = useToast()

  const send = async (choice: Choice): Promise<Sent> => {
    const standing = standingOf(choice, items)
    if (standing !== 'same') {
      unsettle(choice.key)
      return { isSent: false, why: words[standing], canSendAgain: false }
    }
    try {
      await sendAnswer(choice.item, choice.draft, choice.draft)
      onSent(choice.key)
      return { isSent: true }
    } catch (failure) {
      // It was not signed: the request is open still, and comes back to be answered.
      unsettle(choice.key)
      return { isSent: false, why: sendFailureText(t, failure), canSendAgain: true }
    }
  }
  const onLeft = (unsent: readonly Choice[]): void => {
    keepHeld([])
    toast(unsentWords(words, unsent.map(titleOf)))
  }
  const back = useHeldBack<Choice>({
    send,
    onLeft,
    onFailedAfterLeave: (choice, { why }) => toast(words.failedAfterLeave(titleOf(choice), why), 'error'),
  })
  const { held } = back
  useEffect(() => keepHeld(held.map(titleOf)), [held])
  return back
}

/** A comment starts a discussion immediately. */
function useComment({ draftOf, onSent, onDraft }: RunInput, { settle }: Order, say: (words: string) => void, sendAnswer: SendAnswer) {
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
      await sendAnswer(item, { ...kept, choice: null }, kept)
      onSent(item.key)
      settle(item.key, { is: 'inTalk', freed: 0 })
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
export function useRun(input: RunInput): Run {
  const { t, fmt } = useI18n()
  const order = useOrder(input)
  const { open, settled, total, settle, unsettle, reopen, skip } = order
  const [said, say, sayNothing] = useSaid()
  const sendAnswer = useSendAnswer()
  const back = useAnswers(input, order, sendAnswer)
  const { held } = back
  const comment = useComment(input, order, say, sendAnswer)
  return {
    open,
    settled,
    total,
    held: held.at(-1),
    said,
    failed: back.failed,
    isOver: open === undefined && said === undefined && held.length === 0 && back.sending.length === 0 && back.failed === undefined,
    answer: (item, draft) => {
      sayNothing()
      input.onDraft(item.key, { choice: draft.choice })
      settle(item.key, { is: 'decided', freed: freedBy(item) })
      back.hold(choiceOf(item, draft))
    },
    comment: (item, shownText) => void comment(item, shownText),
    putOff: (item, until, takeBack) => {
      settle(item.key, { is: 'putOff', freed: 0 })
      say(heldWords(t, fmt, until === undefined ? {} : { until: timestampOf(until) }, new Date()), () => {
        sayNothing()
        unsettle(item.key)
        reopen(item.key)
        takeBack()
      })
    },
    approved: (entry) => {
      settle(entry.key, { is: 'decided', freed: 0 })
      say(t.oneByOne.approved)
    },
    skip,
    undo: () => undoLast(said, back, order),
    cancelPending: back.cancelPending,
    again: () => {
      const choice = back.again()
      if (choice !== undefined) settle(choice.key, { is: 'decided', freed: freedBy(choice.item) })
    },
  }
}

const titleOf = ({ item }: Choice): string => item.request.title
