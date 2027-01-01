import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach, beforeEach } from 'vitest'
import '../i18n/areas/all'
import { keyLoadsEnded } from '../device/useDeviceKey'
import { forgetAsOnANewPage } from '../entities/draft/model/keptDrafts'
import { MOCK_TOKEN } from '../mock/node'
import { failedAttempt, pageOf } from './failedAttempt'
import { installShiftedClock } from './shiftedClock'

// A test of logic runs in Node, with no page to set up or clear (see vitest.config.ts).
const hasPage = typeof document !== 'undefined'

// Run as if it were another day, when asked to (`AGENCY_TEST_NOW`, see shiftedClock.ts); nothing changes without it.
installShiftedClock(globalThis, process.env.AGENCY_TEST_NOW)

// The tests' page hides a popover and has no way to open one: here it is shown once it is asked to open. How it closes is the browser tests' to say (e2e/accountMenu.spec.ts).
if (hasPage) {
  HTMLElement.prototype.showPopover ??= function (this: HTMLElement) {
    this.style.display = 'block'
  }
  HTMLElement.prototype.hidePopover ??= function (this: HTMLElement) {
    this.style.display = ''
  }
}

// Making the device key (WebCrypto) can take longer than a second on a busy machine, as it does the first
// time after a build. Waiting longer costs nothing when the answer comes sooner.
configure({ asyncUtilTimeout: 10_000 })

// The served index.html carries the page's token; the tests' page carries the mock node's.
beforeEach(() => {
  if (!hasPage) return
  const meta = document.createElement('meta')
  meta.name = 'agency-token'
  meta.content = MOCK_TOKEN
  document.head.append(meta)
})

afterEach(async () => {
  if (!hasPage) return
  document.head.querySelector('meta[name="agency-token"]')?.remove()
  cleanup()
  // A device key still being made notes itself in the storage when it is done: the storage is cleared after that, not before, so that no test starts with a note of the last one's.
  await keyLoadsEnded()
  window.localStorage.clear()
  window.sessionStorage.clear()
  forgetAsOnANewPage()
  window.history.replaceState(null, '', '/')
})

// CI runs a failing test again and keeps only that it passed on a retry (see vitest.config.ts), so each failed attempt says why in the log, with the words of
// its page. Registered after the cleanup above, so that it runs before it: the page is still there.
afterEach(({ task }) => {
  if (process.env.CI && task.result?.state === 'fail') console.error(failedAttempt(task, pageOf(document.body)))
})

// jsdom does not implement scrolling; the router calls it on navigation.
if (hasPage) window.scrollTo = () => undefined
