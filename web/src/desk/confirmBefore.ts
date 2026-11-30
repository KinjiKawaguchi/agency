import { useSyncExternalStore } from 'react'

/** Whether a confirmation comes before a decision is signed and sent. It is asked each time until the owner turns it off, in the confirmation or in the settings, which hold one value. */
const KEY = 'agency.inbox.confirmBefore'

const listeners = new Set<() => void>()

function read(): boolean {
  try {
    return window.localStorage.getItem(KEY) !== 'off'
  } catch {
    return true
  }
}

export function setConfirmBefore(isOn: boolean): void {
  try {
    if (isOn) window.localStorage.removeItem(KEY)
    else window.localStorage.setItem(KEY, 'off')
  } catch {
    // Not stored: it holds until the page is closed.
  }
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/**
 * Whether a decision is confirmed before it is signed: the one place that says it. The setting asks for it, and so does what the owner has not seen (an explanation that changed
 * since they last read it), whatever the setting says.
 */
export const shouldConfirm = (setting: boolean, hasChangedSinceConfirm = false): boolean => setting || hasChangedSinceConfirm

/** Whether a confirmation comes before deciding; true until it is turned off. */
export const useConfirmBefore = (): boolean => useSyncExternalStore(subscribe, read, () => true)
