import type { Page } from '@playwright/test'

/**
 * A stand-in for the browser's speech recognition: a headless Chromium has one, and asking it whether it is `available` ends the page. The page starts it and the test makes it hear. It says it
 * recognizes on the device, so the page asks nothing before it listens; with `isOnDevice` false it sends the audio away, and the page asks. `answersAfterMs` is how long it takes to say so.
 */
export async function withStandInRecognition(page: Page, isOnDevice = true, answersAfterMs = 0): Promise<void> {
  await page.addInitScript(([isHere, waitMs]) => {
    type Result = { isFinal: boolean; 0: { transcript: string } }
    const control: { current: { onresult: ((event: unknown) => void) | null; onend: (() => void) | null } | null; started: number } = { current: null, started: 0 }
    class StandIn {
      static available = async () => {
        if (waitMs > 0) await new Promise((resolve) => setTimeout(resolve, waitMs))
        return isHere ? 'available' : 'unavailable'
      }
      onresult: ((event: unknown) => void) | null = null
      onerror: ((event: unknown) => void) | null = null
      onend: (() => void) | null = null
      start() {
        control.current = this
        control.started += 1
      }
      stop() {
        this.onend?.()
      }
      abort() {}
    }
    // As the browser's continuous recognition: the event holds every result of the session, and `resultIndex` is where the changed ones start.
    let session: Result[] = []
    const say = (text: string, isFinal: boolean) => {
      const open = session.findIndex((one) => !one.isFinal)
      const resultIndex = open === -1 ? session.length : open
      session = [...session.slice(0, resultIndex), Object.assign([{ transcript: text }], { isFinal }) as unknown as Result]
      control.current?.onresult?.({ resultIndex, results: Object.assign([...session], { length: session.length }) })
    }
    Object.assign(window, { SpeechRecognition: StandIn, __speech: { say, control } })
  }, [isOnDevice, answersAfterMs] as const)
}

/** Has the stand-in hear `text`: finished, or still guessed at. */
export async function hearInPage(page: Page, text: string, isFinal: boolean): Promise<void> {
  await page.evaluate(([words, isDone]) => (window as unknown as { __speech: { say: (text: string, isFinal: boolean) => void } }).__speech.say(words as string, isDone as boolean), [text, isFinal] as const)
}
