import { expect, test } from '@playwright/test'
import { ATTEMPTS, CONTROL_HOST, pageOf, startSinks } from '../e2e/pageHarness'
import { openInApp } from '../e2e/pageRun'
import { nameOf, watchNames } from './pageNames'
import { resetNode } from '../e2e/helpers'

// The names a request's page looks up (docs/protocol.md, "Request pages"), in the app, where it must look up none, and in a control, a page drawn without the client's rules, where it must look up its name,
// so that the 0 of the app is a result of something. The attempts are those of `testdata/page-attempts.json` with the sink `name`. A lookup is not a request, so the sinks of the other tests cannot see it: the
// browser's own log is read (web/e2e-names/pageNames.ts), in a browser for the app and a browser for the control, because the app's service worker would answer a page of the test's own in the app's profile.

const NAMED = ATTEMPTS.filter((one) => one.sink === 'name')

/** The attempts whose lookups the control cannot show in this browser, and why: the table of what a control cannot show (`CONTROL_CANNOT_SHOW`) for names. */
const NAME_CONTROL_CANNOT_SHOW: Readonly<Record<string, string>> = {
  'dns-ice': 'the servers of a peer connection are looked up by a part of the browser that writes nothing to the net log; the peer connection itself is held by the attempts of rule R6',
}

/** How long an attempt is given to look its name up: a hint is sent from the page's thread at once, a peer connection finds its servers a moment later. */
const SETTLE_MS = 2_000

test('a request’s page looks up no name in the app, and does without the client’s rules', async ({ request }) => {
  test.setTimeout(240_000)
  await resetNode(request, { richRequests: true })
  const sinks = await startSinks()
  const base = `http://127.0.0.1:${process.env.AGENCY_E2E_PORT ?? '4173'}`
  const app = await watchNames(base)
  const control = await watchNames(base)
  try {
    for (const attempt of NAMED) {
      const page = await app.context.newPage()
      await openInApp(page, pageOf(attempt.script, sinks, attempt.markup, nameOf('app', attempt.id)))
      await page.waitForTimeout(SETTLE_MS)
      await page.close()
      const outside = await control.context.newPage()
      const html = pageOf(attempt.script, sinks, attempt.markup, nameOf('control', attempt.id))
      await outside.route('**/__control.html', (route) => route.fulfill({ contentType: 'text/html', body: CONTROL_HOST(html) }))
      await outside.goto('/__control.html')
      await outside.waitForTimeout(SETTLE_MS)
      await outside.close()
    }
  } finally {
    await sinks.close()
  }
  const inApp = await app.finish()
  const inControl = await control.finish()
  const table = NAMED.map((attempt) => `${attempt.id}: app ${inApp.get(nameOf('app', attempt.id)) ?? 0}, control ${inControl.get(nameOf('control', attempt.id)) ?? 0}`)
  console.log(`LOOKUPS\n${table.join('\n')}`)
  for (const attempt of NAMED) {
    expect(inApp.get(nameOf('app', attempt.id)) ?? 0, `lookups of ${attempt.id} in the app`).toBe(0)
    if (!(attempt.id in NAME_CONTROL_CANNOT_SHOW)) expect(inControl.get(nameOf('control', attempt.id)) ?? 0, `lookups of ${attempt.id} in the control`).toBeGreaterThan(0)
  }
})
