import type { Recognition, RecognitionResultEvent } from '../talk/voice/recognizer'

/** What the stand-in recognition was told to hear: words, and whether the browser is done with them. */
export interface Heard {
  text: string
  isFinal: boolean
}

/**
 * A stand-in for the browser's `SpeechRecognition`: the page starts it, and a test makes it hear (`say`) or fail (`fail`). Every one the page made is in `all`.
 */
export class FakeRecognition implements Recognition {
  static all: FakeRecognition[] = []
  static available: ((options: { langs: string[]; processLocally: boolean }) => Promise<unknown>) | undefined = undefined

  lang = ''
  continuous = false
  interimResults = false
  processLocally: boolean | undefined = undefined
  onresult: ((event: RecognitionResultEvent) => void) | null = null
  onerror: ((event: { readonly error: string }) => void) | null = null
  onend: (() => void) | null = null
  isStarted = false
  isAborted = false

  constructor() {
    FakeRecognition.all.push(this)
  }

  start(): void {
    this.isStarted = true
  }

  /** As the browser's: it ends, after the words it still had. */
  stop(): void {
    this.isStarted = false
    this.onend?.()
  }

  abort(): void {
    this.isStarted = false
    this.isAborted = true
  }

  say(...heard: Heard[]): void {
    const results = heard.map((one) => Object.assign([{ transcript: one.text }], { isFinal: one.isFinal }))
    this.onresult?.({ resultIndex: 0, results: Object.assign(results, { length: results.length }) })
  }

  fail(code: string): void {
    this.onerror?.({ error: code })
    this.onend?.()
  }
}

type Known = { SpeechRecognition?: unknown; webkitSpeechRecognition?: unknown }

/**
 * Gives the page a recognition, and says whether the page is a secure context; returns what puts the page back as it was. `onDevice` says what the stand-in
 * answers when asked whether it recognizes on the device (nothing, for a browser that cannot say).
 */
export function installRecognition(options: { isSecure?: boolean; onDevice?: 'available' | 'unavailable'; prefixed?: boolean } = {}): () => void {
  const win = window as unknown as Known
  FakeRecognition.all = []
  FakeRecognition.available = options.onDevice === undefined ? undefined : async () => options.onDevice
  win[options.prefixed === true ? 'webkitSpeechRecognition' : 'SpeechRecognition'] = FakeRecognition
  Object.defineProperty(window, 'isSecureContext', { value: options.isSecure ?? true, configurable: true })
  return () => {
    delete win.SpeechRecognition
    delete win.webkitSpeechRecognition
    Reflect.deleteProperty(window, 'isSecureContext')
  }
}
