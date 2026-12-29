import { useCallback, useSyncExternalStore } from 'react'

/**
 * Looks that are tried on the real screens before one of them is chosen. The first is what everybody sees. Who turns on the developer features in the settings
 * can choose another; both are kept in that browser, and turning them off forgets the look too. A trial ends by a change of the code that keeps one look and takes the others and their entry here away.
 */
export const TRIALS = {
  choice: ['thumb', 'line', 'ink', 'ground', 'joined', 'apart'],
} as const

type Trial = keyof typeof TRIALS
export type LookOf<Name extends Trial> = (typeof TRIALS)[Name][number]

const SWITCH_KEY = 'agency.trials'
const LATENCY_KEY = 'agency.latency'
const keyOf = (name: Trial): string => `agency.trial.${name}`
const TRIAL_NAMES = Object.keys(TRIALS) as Trial[]

const listeners = new Set<() => void>()
const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** Storage can be refused; then nothing is tried and the first look stands. */
function read(key: string): string | null {
  try {
    return window.localStorage.getItem(key)
  } catch {
    return null
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) window.localStorage.removeItem(key)
    else window.localStorage.setItem(key, value)
  } catch {
    return
  }
  for (const listener of listeners) listener()
}

/** Turns the trials on or off in this browser. Off, the looks that were chosen are forgotten too, and the page of the latency goes. */
export function setTrying(isOn: boolean): void {
  if (isOn) return write(SWITCH_KEY, 'on')
  for (const key of [SWITCH_KEY, LATENCY_KEY, ...TRIAL_NAMES.map(keyOf)]) write(key, null)
}

const isTrying = (): boolean => read(SWITCH_KEY) === 'on'

export const useIsTrying = (): boolean => useSyncExternalStore(subscribe, isTrying)

/** Whether the main menu leads to the page of the latency, which is for developers. */
export const setLatencyShown = (isShown: boolean): void => write(LATENCY_KEY, isShown ? 'on' : null)

const isLatencyShown = (): boolean => isTrying() && read(LATENCY_KEY) === 'on'

export const useIsLatencyShown = (): boolean => useSyncExternalStore(subscribe, isLatencyShown)

export function useTrial<Name extends Trial>(name: Name): { look: LookOf<Name>; setLook: (look: LookOf<Name>) => void } {
  const looks: readonly LookOf<Name>[] = TRIALS[name]
  const kept = useSyncExternalStore(subscribe, () => (isTrying() ? read(keyOf(name)) : null))
  const setLook = useCallback((look: LookOf<Name>) => write(keyOf(name), look), [name])
  return { look: looks.find((one) => one === kept) ?? looks[0]!, setLook }
}
