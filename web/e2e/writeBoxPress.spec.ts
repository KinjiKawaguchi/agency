import { expect, test, type Locator, type Page } from '@playwright/test'
import { enrolBrowser, openComments, resetNode, showFirstRequest } from './helpers'
import { withStandInRecognition } from './standInRecognition'

// On a phone the microphone and the button that sends take a finger's press on 44 px, though each is drawn 36 px, in the chat and in the comments of a request.

const WIDTHS = [390, 320] as const
const DRAWN = 36
const PRESSED = 44

interface Place { name: string; open: (page: Page) => Promise<Locator> }
const PLACES: readonly Place[] = [
  {
    name: 'the chat',
    open: async (page) => {
      await page.goto('/talk/acme/app/lead')
      const box = page.locator('.talk-dock [data-slot="write-box"]')
      await expect(box.getByRole('button', { name: 'Voice input' })).toBeVisible()
      return box
    },
  },
  {
    name: 'the comments',
    open: async (page) => {
      await page.goto('/desk')
      await showFirstRequest(page)
      const box = (await openComments(page)).locator('[data-slot="write-box"]')
      await expect(box.getByRole('button', { name: 'Voice input' })).toBeVisible()
      return box
    },
  },
]

interface Rect { left: number; top: number; right: number; bottom: number }
interface Measured {
  drawn: Rect
  /** What takes a press for the button, as the browser finds it at each point (the centre of each pixel) around it. */
  pressed: Rect
  /** Points inside `pressed` that are another element's. */
  holes: number
}

/** The box as it stands: its two buttons, its frame, and where the words of its field end. */
const measured = (box: Locator) =>
  box.evaluate((frame) => {
    const rectOf = ({ left, top, right, bottom }: DOMRect) => ({ left, top, right, bottom })
    const buttonOf = (button: Element) => {
      const drawn = button.getBoundingClientRect()
      const [left, top] = [Math.floor(drawn.left) - 16, Math.floor(drawn.top) - 16]
      const points = Array.from({ length: 70 * 70 }, (_, at) => ({ x: left + (at % 70) + 0.5, y: top + Math.floor(at / 70) + 0.5 }))
      const own = points.filter(({ x, y }) => document.elementFromPoint(x, y) === button || button.contains(document.elementFromPoint(x, y)))
      const pressed = { left: Math.min(...own.map((one) => one.x)) - 0.5, right: Math.max(...own.map((one) => one.x)) + 0.5, top: Math.min(...own.map((one) => one.y)) - 0.5, bottom: Math.max(...own.map((one) => one.y)) + 0.5 }
      return { drawn: rectOf(drawn), pressed, holes: (pressed.right - pressed.left) * (pressed.bottom - pressed.top) - own.length }
    }
    const field = frame.querySelector('textarea') as HTMLElement
    const [voice, send] = [...frame.querySelectorAll('button')].map(buttonOf)
    return { voice, send, frame: rectOf(frame.getBoundingClientRect()), wordsEnd: field.getBoundingClientRect().right - Number.parseFloat(getComputedStyle(field).paddingRight) }
  })

function expectFingerSize({ pressed, holes }: Measured): void {
  // The browser rounds an edge to a pixel, so that a side can come out one short.
  for (const side of [pressed.right - pressed.left, pressed.bottom - pressed.top]) expect(Math.abs(side - PRESSED)).toBeLessThanOrEqual(1)
  expect(holes).toBe(0)
}

for (const width of WIDTHS) {
  for (const place of PLACES) {
    test.describe(`${place.name} at ${width} px`, () => {
      test.use({ hasTouch: true, viewport: { width, height: 740 } })

      test.beforeEach(async ({ page, request }) => {
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await resetNode(request, { conversations: true })
        await withStandInRecognition(page)
        await enrolBrowser(page, request)
      })

      for (const state of ['empty', 'with words'] as const) {
        test(`each button has a finger’s size, ${state}, inside the box and clear of the words and of the other button`, async ({ page }) => {
          const box = await place.open(page)
          const send = box.locator('.write-send')
          if (state === 'with words') await box.getByRole('textbox').fill('One\ntwo\nthree')
          // The button is drawn smaller while there is nothing to send, and comes to its size in a moment.
          await expect(send).toBeEnabled({ enabled: state === 'with words' })
          await expect.poll(async () => Math.round((await send.boundingBox())?.width ?? 0)).toBe(state === 'empty' ? 31 : DRAWN)
          const at = await measured(box)
          const [voice, sends] = [at.voice as Measured, at.send as Measured]
          expect(voice.drawn.right - voice.drawn.left).toBeCloseTo(DRAWN, 0)
          expectFingerSize(voice)
          expectFingerSize(sends)
          expect(voice.pressed.right).toBeLessThanOrEqual(sends.pressed.left)
          expect(voice.pressed.left).toBeGreaterThanOrEqual(at.wordsEnd - 0.5)
          for (const { pressed } of [voice, sends]) {
            expect(pressed.right).toBeLessThanOrEqual(at.frame.right)
            expect(pressed.top).toBeGreaterThanOrEqual(at.frame.top)
            expect(pressed.bottom).toBeLessThanOrEqual(at.frame.bottom)
          }
        })
      }

      test('a tap at the edge of one is taken by that one alone', async ({ page }) => {
        const sent: string[] = []
        page.on('request', (one) => {
          if (one.method() === 'POST' && (one.postData() ?? '').includes('One line')) sent.push(one.url())
        })
        const box = await place.open(page)
        const field = box.getByRole('textbox')
        await field.fill('One line')
        const send = box.locator('.write-send')
        const listens = box.locator('button[aria-pressed]')
        await expect(send).toBeEnabled()
        const at = await measured(box)
        const [voice, sends] = [at.voice as Measured, at.send as Measured]
        const middle = (sends.drawn.top + sends.drawn.bottom) / 2

        await page.touchscreen.tap(voice.pressed.right - 1, middle)
        await expect(listens).toHaveAttribute('aria-pressed', 'true')
        await expect(field).toHaveValue('One line')
        await page.touchscreen.tap(voice.pressed.left + 1, voice.pressed.top + 1)
        await expect(listens).toHaveAttribute('aria-pressed', 'false')
        await expect(field).toHaveValue('One line')

        expect(sent).toEqual([])
        await page.touchscreen.tap(sends.pressed.left + 1, sends.pressed.bottom - 1)
        await expect.poll(() => sent.length).toBe(1)
        // The microphone was not pressed with it: nothing listens where the box is still there.
        await expect(box.locator('button[aria-pressed="true"]')).toHaveCount(0)
      })
    })
  }
}
