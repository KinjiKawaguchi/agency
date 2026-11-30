// What the page asks of the browser's speech recognition (the Web Speech API), and how it reads what comes back. The recognizer is the browser's, not Agency's:
// some browsers do the recognition on the device, and others send the audio to their maker's service. The page never sees where it goes, so it asks for the
// device where the browser offers that (`processLocally`) and says so to the owner where it does not (docs/data.md, "What leaves the machine, and to whom").
import type { Locale } from '../../i18n/locale'

/** The languages the owner can speak in. */
export const VOICE_LANGUAGES = ['ja-JP', 'en-US'] as const
export type VoiceLanguage = (typeof VOICE_LANGUAGES)[number]

export const isVoiceLanguage = (value: unknown): value is VoiceLanguage => VOICE_LANGUAGES.some((language) => language === value)

/** The language to speak in until the owner picks one: the page's own. */
export const voiceLanguageOf = (locale: Locale): VoiceLanguage => (locale === 'ja' ? 'ja-JP' : 'en-US')

/** One result of a recognition: its best words, and whether the browser is done with them. */
interface RecognitionResult {
  readonly isFinal: boolean
  readonly length: number
  readonly [index: number]: { readonly transcript: string }
}

export interface RecognitionResultEvent {
  readonly resultIndex: number
  readonly results: { readonly length: number; readonly [index: number]: RecognitionResult }
}

export interface Recognition {
  lang: string
  continuous: boolean
  interimResults: boolean
  processLocally?: boolean
  onresult: ((event: RecognitionResultEvent) => void) | null
  onerror: ((event: { readonly error: string }) => void) | null
  onend: (() => void) | null
  start(): void
  stop(): void
  abort(): void
}

export interface RecognitionClass {
  new (): Recognition
  /** Newer browsers: whether recognition on the device is there for these languages (`available`, `downloadable`, `downloading`, `unavailable`). */
  available?: (options: { langs: string[]; processLocally: boolean }) => Promise<unknown>
}

/** The browser's recognition, when it has one and the page is a secure context (the browser asks for the microphone only there); otherwise nothing, and the page draws no voice at all. */
export function recognitionIn(win: Window): RecognitionClass | undefined {
  if (!win.isSecureContext) return undefined
  const known = win as unknown as { SpeechRecognition?: RecognitionClass; webkitSpeechRecognition?: RecognitionClass }
  return known.SpeechRecognition ?? known.webkitSpeechRecognition
}

/** Whether this browser recognizes `language` on the device. A browser that cannot say is taken to send the audio away. */
export async function isOnDevice(recognition: RecognitionClass, language: VoiceLanguage): Promise<boolean> {
  if (typeof recognition.available !== 'function') return false
  try {
    return (await recognition.available({ langs: [language], processLocally: true })) === 'available'
  } catch {
    return false
  }
}

/** What went wrong, in the kinds the page has words for. */
export type VoiceProblem = 'blocked' | 'network' | 'noMicrophone' | 'language' | 'failed'

/** The kind of a recognition error code; none for the codes that only say nothing was heard or that the page itself stopped it. */
export function problemOf(code: string): VoiceProblem | undefined {
  switch (code) {
    case 'not-allowed':
    case 'service-not-allowed':
      return 'blocked'
    case 'network':
      return 'network'
    case 'audio-capture':
      return 'noMicrophone'
    case 'language-not-supported':
      return 'language'
    case 'no-speech':
    case 'aborted':
      return undefined
    default:
      return 'failed'
  }
}

/** The words a result event finished and the words it still guesses at, from the result it starts at. */
export function wordsOf(event: RecognitionResultEvent): { final: string; interim: string } {
  let final = ''
  let interim = ''
  for (let index = event.resultIndex; index < event.results.length; index += 1) {
    const result = event.results[index]
    const words = result?.[0]?.transcript ?? '' // stand-in-ok(device): what this browser's recognizer heard, never a value of the node
    if (result?.isFinal === true) final += words
    else interim += words
  }
  return { final, interim }
}
