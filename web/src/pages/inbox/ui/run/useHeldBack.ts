import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'

/** How long a choice is held back before it is signed and sent, and can be taken back, in ms. */
export const HELD_MS = 5000

/** What becomes of a choice whose time is over: it was sent, or it was not, why, and whether the same can be sent again. */
export type Sent = { isSent: true } | ({ isSent: false } & NotSent)
export interface NotSent {
  why: string
  canSendAgain: boolean
}

interface HeldBackProps<Choice extends { key: string }> {
  /** Signs a choice and sends it. It is called once the time of the choice is over, and never before. */
  send: (choice: Choice) => Promise<Sent>
  /** Told of the choices that were still held back as the screen went away: none of them was sent. */
  onLeft: (unsent: readonly Choice[]) => void
  /** A send already in progress failed after the viewer left. */
  onFailedAfterLeave: (choice: Choice, failure: NotSent) => void
}

export interface HeldBack<Choice> {
  /** The choices that can still be taken back, oldest first. */
  held: readonly Choice[]
  /** Those whose time is over and that are being signed. */
  sending: readonly Choice[]
  /** The last one that could not be sent, until it is sent again or another choice is made. */
  failed: ({ choice: Choice } & NotSent) | undefined
  hold: (choice: Choice) => void
  /** Takes the newest one back, and answers it. */
  undo: () => Choice | undefined
  /** Stops pending timers as the viewer leaves and returns the keys that were cancelled. */
  cancelPending: () => readonly string[]
  /** Sends the one that failed again, at once, as its time to be taken back is over; and answers it. */
  again: () => Choice | undefined
}

function usePending<Choice extends { key: string }>(props: HeldBackProps<Choice>, held: readonly Choice[]) {
  const latest = useRef({ ...props, held })
  useLayoutEffect(() => {
    latest.current = { ...props, held }
  })
  const timers = useRef(new Map<string, ReturnType<typeof setTimeout>>())
  const hasLeft = useRef(false)
  const cancelPending = useCallback(() => {
    hasLeft.current = true
    const running = timers.current
    const cancelled = [...running.keys()]
    const unsent = latest.current.held.filter(({ key }) => running.has(key))
    for (const timer of running.values()) clearTimeout(timer)
    running.clear()
    if (unsent.length > 0) latest.current.onLeft(unsent)
    return cancelled
  }, [])
  useEffect(() => {
    hasLeft.current = false
    return () => { cancelPending() }
  }, [cancelPending])
  return { latest, timers, hasLeft, cancelPending }
}

/**
 * Holds each choice back for its own five seconds. Nothing is signed or sent before they are over: until then a choice is only in this page, so taking it back, leaving the screen, and closing or
 * reloading the page all end it without a trace. A choice made while another is held back does not hurry that one.
 */
export function useHeldBack<Choice extends { key: string }>(props: HeldBackProps<Choice>): HeldBack<Choice> {
  const [held, setHeld] = useState<readonly Choice[]>([]) // stand-in-ok(device): what is held back is only on this device
  const [sending, setSending] = useState<readonly Choice[]>([]) // stand-in-ok(device): what this device is sending now
  const [failed, setFailed] = useState<{ choice: Choice } & NotSent>()
  const { latest, timers, hasLeft, cancelPending } = usePending(props, held)
  const without = (choices: readonly Choice[], { key }: Choice): readonly Choice[] => choices.filter((one) => one.key !== key)

  const sendNow = useCallback(async (choice: Choice) => {
    timers.current.delete(choice.key)
    setHeld((now) => without(now, choice))
    setSending((now) => [...now, choice])
    const sent = await latest.current.send(choice)
    if (hasLeft.current) {
      if (!sent.isSent) latest.current.onFailedAfterLeave(choice, sent)
      return
    }
    setSending((now) => without(now, choice))
    if (!sent.isSent) setFailed({ choice, why: sent.why, canSendAgain: sent.canSendAgain })
  }, [])

  const hold = useCallback(
    (choice: Choice) => {
      setFailed(undefined)
      setHeld((now) => [...without(now, choice), choice])
      clearTimeout(timers.current.get(choice.key))
      timers.current.set(choice.key, setTimeout(() => void sendNow(choice), HELD_MS))
    },
    [sendNow],
  )

  const undo = useCallback(() => {
    const newest = latest.current.held.at(-1)
    if (newest === undefined || !timers.current.has(newest.key)) return undefined
    clearTimeout(timers.current.get(newest.key))
    timers.current.delete(newest.key)
    setHeld((now) => without(now, newest))
    return newest
  }, [])

  const again = useCallback(() => {
    if (failed?.canSendAgain !== true) return undefined
    setFailed(undefined)
    void sendNow(failed.choice)
    return failed.choice
  }, [failed, sendNow])

  return { held, sending, failed, hold, undo, again, cancelPending }
}
