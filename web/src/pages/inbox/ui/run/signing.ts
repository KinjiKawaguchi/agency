import { useEffect, useMemo, useSyncExternalStore } from 'react'
import type { KeptDecision } from '@/entities/outbox'
import type { DeskItem } from '@/entities/request'
import type { Choice } from './choice'

/**
 * The answers that this page is signing now (`whileSigning`). They outlast the screen where they were given: whoever leaves the inbox and comes back finds them on their way. A reload ends the
 * signing, and this with it, so what an earlier page left behind is never here.
 */
let answers: readonly Choice[] = []
const readers = new Set<() => void>()
/** Told of each answer that was signed and is kept to be sent. */
export const signedListeners = new Set<(item: DeskItem, kept: KeptDecision) => void>()

export const signingNow = (): readonly Choice[] => answers

export function setSigningNow(next: readonly Choice[]): void {
  answers = next
  for (const read of readers) read()
}

const subscribe = (read: () => void): (() => void) => {
  readers.add(read)
  return () => readers.delete(read)
}

/** The answers of this account that are being signed: the page can have another viewer before they are. */
export function useSigningNow(account: string | undefined, onSigned: (item: DeskItem, kept: KeptDecision) => void): readonly Choice[] {
  useEffect(() => {
    signedListeners.add(onSigned)
    return () => void signedListeners.delete(onSigned)
  })
  const all = useSyncExternalStore(subscribe, signingNow)
  return useMemo(() => all.filter((one) => one.account === account), [all, account])
}
