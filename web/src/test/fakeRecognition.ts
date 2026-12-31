import type { Recognition, RecognitionResultEvent } from '@/shared/voice-recognition'

/** What the stand-in recognition was told to hear: words, and whether the browser is done with them. */
export interface Heard {
  text: string
  isFinal: boolean
}

const resultOf = (one: Heard) => Object.assign([{ transcript: one.text }], { isFinal: one.isFinal })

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

  /** Every result of this session so far, as the browser keeps them: the final ones, and the one still guessed at last. */
  private session: Array<ReturnType<typeof resultOf>> = []

  /**
   * What the browser does with a continuous recognition: the event holds every result of the session, and `resultIndex` says where the ones that
   * changed start, which is the first that was not final yet (or after the last). What is `heard` replaces them from there.
   */
  say(...heard: Heard[]): void {
    const open = this.session.findIndex((result) => !result.isFinal)
    const resultIndex = open === -1 ? this.session.length : open
    this.session = [...this.session.slice(0, resultIndex), ...heard.map(resultOf)]
    this.onresult?.({ resultIndex, results: Object.assign([...this.session], { length: this.session.length }) })
  }

  fail(code: string): void {
    this.onerror?.({ error: code })
    this.onend?.()
  }
}

type Known = { SpeechRecognition?: unknown; webkitSpeechRecognition?: unknown }

/**
 * Gives the page a recognition, and says whether the page is a secure context; returns what puts the page back as it was. `onDevice` says what the stand-in
 * answers when asked whether it recognizes on the device (nothing, for a browser that cannot say), or the languages it does so for; `answersAfterMs`, how long it takes to.
 */
export function installRecognition(options: { isSecure?: boolean; onDevice?: 'available' | 'unavailable' | readonly string[]; answersAfterMs?: number; prefixed?: boolean } = {}): () => void {
  const win = window as unknown as Known
  FakeRecognition.all = []
  FakeRecognition.available = options.onDevice === undefined ? undefined : async ({ langs }) => {
    if (options.answersAfterMs !== undefined) await new Promise((resolve) => setTimeout(resolve, options.answersAfterMs))
    return typeof options.onDevice === 'string' ? options.onDevice : langs.every((one) => options.onDevice?.includes(one)) ? 'available' : 'unavailable'
  }
  win[options.prefixed === true ? 'webkitSpeechRecognition' : 'SpeechRecognition'] = FakeRecognition
  Object.defineProperty(window, 'isSecureContext', { value: options.isSecure ?? true, configurable: true })
  return () => {
    delete win.SpeechRecognition
    delete win.webkitSpeechRecognition
    Reflect.deleteProperty(window, 'isSecureContext')
  }
}
