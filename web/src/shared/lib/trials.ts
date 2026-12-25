import { useCallback, useSyncExternalStore } from 'react'

/**
 * Looks that are tried on the real screens before one of them is chosen. The first is what everybody sees. Who opens the settings once with `?trials=on` gets a switch in the settings (and
 * loses it, and the look chosen with it, with `?trials=off`); it is kept in that browser. A trial ends by a change of the code that keeps one look and takes the others and their entry here away.
 */
export const TRIALS = {
  choice: ['thumb', 'line', 'ink', 'ground', 'joined', 'apart'],
} as const

type Trial = keyof typeof TRIALS
export type LookOf<Name extends Trial> = (typeof TRIALS)[Name][number]

const SWITCH_KEY = 'agency.trials'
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

/** Reads `?trials=` of the address the page was opened with. */
export function readTrialsOf(search: string): void {
  const asked = new URLSearchParams(search).get('trials')
  if (asked === 'on') write(SWITCH_KEY, 'on')
  if (asked === 'off') for (const key of [SWITCH_KEY, ...TRIAL_NAMES.map(keyOf)]) write(key, null)
}

if (typeof window !== 'undefined') readTrialsOf(window.location.search)

const isTrying = (): boolean => read(SWITCH_KEY) === 'on'

export const useIsTrying = (): boolean => useSyncExternalStore(subscribe, isTrying)

export function useTrial<Name extends Trial>(name: Name): { look: LookOf<Name>; setLook: (look: LookOf<Name>) => void } {
  const looks: readonly LookOf<Name>[] = TRIALS[name]
  const kept = useSyncExternalStore(subscribe, () => (isTrying() ? read(keyOf(name)) : null))
  const setLook = useCallback((look: LookOf<Name>) => write(keyOf(name), look), [name])
  return { look: looks.find((one) => one === kept) ?? looks[0]!, setLook }
}
