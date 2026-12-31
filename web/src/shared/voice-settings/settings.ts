import { useSyncExternalStore } from 'react'
import type { Locale } from '@/i18n/locale'
import { isVoiceLanguage, voiceLanguageOf, type VoiceLanguage } from './recognizer'

// What the owner chose about voice, kept in this browser as a convenience: with nothing kept, voice is on, in the page's language, and nothing has been agreed to.
// A browser that keeps nothing (a private window, blocked storage) only forgets, and asks again.
const STORAGE_KEY = 'agency.voice'

export interface VoiceSettings {
  /** Voice turned off by its switch. That takes back the agreement too. */
  isOff: boolean
  /** The language spoken in; none until the owner picks one, and then the page's own. */
  language: VoiceLanguage | undefined
  /** The owner agreed that this browser sends the audio to its maker's service, whatever the language. */
  maySend: boolean
}

const NOTHING_CHOSEN: VoiceSettings = { isOff: false, language: undefined, maySend: false }

function read(): VoiceSettings {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof stored !== 'object' || stored === null) return NOTHING_CHOSEN
    const known = stored as Record<string, unknown>
    return {
      isOff: known.isOff === true,
      language: isVoiceLanguage(known.language) ? known.language : undefined,
      maySend: known.isOff !== true && known.maySend === true,
    }
  } catch {
    return NOTHING_CHOSEN
  }
}

/** Whether the browser kept it. Where it cannot (its storage is full), what was kept before goes too: an agreement that was taken back would stand again on the next page. */
function write(settings: VoiceSettings): boolean {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings))
    return true
  } catch {
    forget()
    return false
  }
}

/** Needs no room in the storage. */
function forget(): void {
  try {
    window.localStorage.removeItem(STORAGE_KEY)
  } catch {
    // A browser that lets the page at no storage has none of it to forget.
  }
}

// One place for the choices, so that the row of the settings and the composer, which are never on a page together but must agree, read the same thing; and so that two parts of one
// page (the row's value and its detail) change together. The snapshot is the parsed text of what is stored, and parsed again only when that text is not the one it was made from.
let held: { raw: string | null; settings: VoiceSettings } | undefined
let memory: VoiceSettings | undefined
const listeners = new Set<() => void>()

function snapshot(): VoiceSettings {
  let raw: string | null
  try {
    raw = window.localStorage.getItem(STORAGE_KEY)
  } catch {
    return memory ?? NOTHING_CHOSEN
  }
  if (memory !== undefined) return memory
  if (held === undefined || held.raw !== raw) held = { raw, settings: read() }
  return held.settings
}

function change(next: (now: VoiceSettings) => VoiceSettings): void {
  const changed = next(snapshot())
  // A browser that keeps nothing holds the choice for this page only, and asks again on the next.
  memory = write(changed) ? undefined : changed
  held = undefined
  for (const listener of listeners) listener()
}

/** An agreement kept for each language (`agreedToSend`) was another question than the one asked here: it counts for nothing, and is not kept. */
function forgetAgreementsByLanguage(): void {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof stored !== 'object' || stored === null || !('agreedToSend' in stored)) return
  } catch {
    return
  }
  write(read())
}

/** What may be done with a microphone that is pressed now: listen, ask first whether the audio may be sent, or neither, as voice is off. `isLocal` is whether the browser keeps the audio on the device. */
export function mayListen(isLocal: boolean): 'listen' | 'ask' | 'off' {
  const now = snapshot()
  if (now.isOff) return 'off'
  return isLocal || now.maySend ? 'listen' : 'ask'
}

/** Has `listener` hear of every change of the choices, in this tab or in another. */
export function onVoiceSettings(listener: () => void): () => void {
  return subscribe(listener)
}

function subscribe(listener: () => void): () => void {
  forgetAgreementsByLanguage()
  // What another tab wrote is newer than what this page holds for itself.
  const onStorage = (event: StorageEvent): void => {
    if (event.key === STORAGE_KEY || event.key === null) memory = undefined
    listener()
  }
  listeners.add(listener)
  window.addEventListener('storage', onStorage)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', onStorage)
  }
}

export interface VoiceChoices {
  settings: VoiceSettings
  /** The language spoken in: the owner's pick, else the page's. */
  language: VoiceLanguage
  /** Turned off, the agreement is taken back: turned on again, it is asked for again. */
  setOff: (isOff: boolean) => void
  setLanguage: (language: VoiceLanguage) => void
  /** The owner agrees that the browser sends the audio away, for every language, which turns voice on; with the language that the question came from, where one was being picked. */
  agreeToSend: (language?: VoiceLanguage) => void
}

export function useVoiceSettings(locale: Locale): VoiceChoices {
  const settings = useSyncExternalStore(subscribe, snapshot, () => NOTHING_CHOSEN)
  return {
    settings,
    language: settings.language ?? voiceLanguageOf(locale),
    setOff: (isOff) => change((now) => ({ ...now, isOff, maySend: now.maySend && !isOff })),
    setLanguage: (language) => change((now) => ({ ...now, language })),
    agreeToSend: (language) => change((now) => ({ isOff: false, language: language ?? now.language, maySend: true })),
  }
}
