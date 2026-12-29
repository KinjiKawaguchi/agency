import { expect, test } from '@playwright/test'
import { askToBeAdded, askWithoutStatingCustody, expectThisDeviceAdded, startTalkingNode, type TestNode } from './harness'
import { teamMissingFromList } from './talkUnavailable'

// A message the team does not take is said so, never lost (RED-77): the team takes messages only from keys in hardware, and this browser's key is added as
// one that states nothing (a `file` key), so the node answers the send with 202 and then the team refuses it. The conversation shows it as not delivered, in our words for the custody refusal with the way to fix it, and the
// agent's runtime is never handed it.
//
// It runs once a node lists `agentMessages` (#824), serves the conversations (#823's Client API) and keeps a local team's refusal (#936).
let node: TestNode

test.beforeAll(async () => {
  node = await startTalkingNode({ account: 'alice', label: 'Alice' }, { talkWith: 'lead', label: 'Lead', reply: { text: 'On it.', afterSeconds: 1 }, custody: ['hardware'] })
})

test.afterAll(async () => {
  await node.stop()
})

test('a message from a key the team does not take is shown as not delivered, with why, and never reaches the agent', async ({ page }) => {
  await askWithoutStatingCustody(page)
  await page.goto(`${node.url}/devices`)
  const code = await askToBeAdded(page)
  expect(await node.approveDevice()).toContain(code)
  await page.reload()
  await expectThisDeviceAdded(page)

  await page.goto(`${node.url}/talk/acme/app/lead`)
  await expect(page.getByText(/^Use the iPhone or Mac app to write to agents on /)).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toHaveCount(0)
  expect(node.recorded('messages.jsonl')).toEqual([])

  await teamMissingFromList(page)
  await page.reload()
  await expect(page.getByText('This team may not take this device’s key.')).toBeVisible()
  const text = 'Where are we on the sign-in page?'
  await page.getByRole('textbox', { name: 'Message to Lead' }).fill(text)
  const sent = page.waitForResponse((response) => response.url().endsWith('/api/orgs/acme/teams/app/messages') && response.request().method() === 'POST')
  await page.getByRole('button', { name: 'Send' }).click()
  expect((await sent).status()).toBe(202)

  const why = page.getByRole('button', { name: 'Not delivered.', exact: true })
  await expect(page.getByRole('alert').filter({ has: why })).toBeVisible({ timeout: 30_000 })
  await why.click()
  const details = page.getByRole('dialog', { name: 'Not delivered. Details' })
  await expect(details).toContainText('This team’s setting does not take a browser’s key.')
  await expect(details).toContainText('There is no need to remove this browser.')
  await page.keyboard.press('Escape')
  await expect(details).toBeHidden()

  await page.reload()
  await expect(page.getByText(text)).toBeVisible()
  await expect(why).toBeVisible()
  await expect(page.getByRole('alert').filter({ has: why })).toHaveCount(0)
  expect(node.recorded('messages.jsonl')).toEqual([])
})
