import { useSyncExternalStore } from 'react'
import type { Locale } from '../../i18n/locale'
import { isVoiceLanguage, voiceLanguageOf, VOICE_LANGUAGES, type VoiceLanguage } from './recognizer'

// What the owner chose about voice, kept in this browser as a convenience: with nothing kept, voice is on, in the page's language, and nothing has been agreed to.
// A browser that keeps nothing (a private window, blocked storage) only forgets, and asks again.
const STORAGE_KEY = 'agency.voice'

export interface VoiceSettings {
  /** Voice turned off: the page draws no microphone. */
  isOff: boolean
  /** The language spoken in; none until the owner picks one, and then the page's own. */
  language: VoiceLanguage | undefined
  /** The languages the owner agreed to speak in knowing that this browser sends the audio to its maker's service. */
  agreedToSend: readonly VoiceLanguage[]
}

const NOTHING_CHOSEN: VoiceSettings = { isOff: false, language: undefined, agreedToSend: [] }

function read(): VoiceSettings {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? 'null')
    if (typeof stored !== 'object' || stored === null) return NOTHING_CHOSEN
    const known = stored as Record<string, unknown>
    return {
      isOff: known.isOff === true,
      language: isVoiceLanguage(known.language) ? known.language : undefined,
      agreedToSend: Array.isArray(known.agreedToSend) ? VOICE_LANGUAGES.filter((language) => (known.agreedToSend as unknown[]).includes(language)) : [],
    }
  } catch {
    return NOTHING_CHOSEN
  }
}

/** Whether the browser kept it. */
function write(settings: VoiceSettings): boolean {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings))
    return true
  } catch {
    return false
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

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

export interface VoiceChoices {
  settings: VoiceSettings
  /** The language spoken in: the owner's pick, else the page's. */
  language: VoiceLanguage
  setOff: (isOff: boolean) => void
  setLanguage: (language: VoiceLanguage) => void
  /** The owner agrees to speak in this language knowing that the browser sends the audio away. */
  agreeToSend: (language: VoiceLanguage) => void
}

export function useVoiceSettings(locale: Locale): VoiceChoices {
  const settings = useSyncExternalStore(subscribe, snapshot, () => NOTHING_CHOSEN)
  return {
    settings,
    language: settings.language ?? voiceLanguageOf(locale),
    setOff: (isOff) => change((now) => ({ ...now, isOff })),
    setLanguage: (language) => change((now) => ({ ...now, language })),
    agreeToSend: (language) => change((now) => (now.agreedToSend.includes(language) ? now : { ...now, agreedToSend: [...now.agreedToSend, language] })),
  }
}
