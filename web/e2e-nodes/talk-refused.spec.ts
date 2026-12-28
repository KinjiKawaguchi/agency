import { expect, test } from '@playwright/test'
import { askToBeAdded, askWithoutStatingCustody, expectThisDeviceAdded, startTalkingNode, type TestNode } from './harness'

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
  const text = 'Where are we on the sign-in page?'
  await page.getByRole('textbox', { name: 'Message to Lead' }).fill(text)
  await page.getByRole('button', { name: 'Send' }).click()

  await expect(page.getByText('Not delivered.', { exact: true })).toBeVisible({ timeout: 30_000 })
  const why = page.getByRole('button', { name: 'Not delivered. Details' })
  await why.click()
  await expect(page.getByRole('dialog').getByText('This browser’s key is not kept where this team takes it.')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('button', { name: 'How to fix' })).toBeVisible()
  await expect(page.getByText(text)).toBeVisible()
  expect(node.recorded('messages.jsonl')).toEqual([])
})
