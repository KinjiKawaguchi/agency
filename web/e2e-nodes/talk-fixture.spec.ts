import { expect, test } from '@playwright/test'
import { existsSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { askWithoutStatingCustody, startTalkingNode, type TestNode } from './harness'

// What the conversation runs stand on (#833): a real node whose team has an agent that takes messages, with the stand-in runtime answering
// `message` and `conversation`, and a team that takes messages from a browser's key. The run of a message and its reply is talk.spec.ts.
let node: TestNode

test.beforeAll(async () => {
  node = await startTalkingNode({ account: 'alice', label: 'Alice' }, { talkWith: 'lead', label: 'Lead', reply: { text: 'On it.', afterSeconds: 1 } })
})

test.afterAll(async () => {
  await node.stop()
})

test('the team offers its agent to talk to, and takes messages from a browser’s key', async ({ request }) => {
  const view = (await (await request.get(`${node.url}/api/orgs/acme/teams/app/view`)).json()) as { view: { people: Array<{ label: string; talkWith?: string }> } }
  expect(view.view.people).toEqual([expect.objectContaining({ label: 'Lead', talkWith: 'lead' })])
  const status = node.agency('status')
  expect(status).not.toMatch(/talk/i)
})

test('a device that states no custody is added at a terminal', async ({ page }) => {
  await askWithoutStatingCustody(page)
  await page.goto(`${node.url}/devices`)
  await page.getByRole('button', { name: 'Add this device' }).click()
  const code = (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
  expect(await node.approveDevice()).toContain(code)
  await page.reload()
  await expect(page.getByText(/This device is added\./)).toBeVisible()
})

test('the org’s root key is kept in the node’s own configuration directory, which goes with the run', () => {
  const keys = join(String(node.env.XDG_CONFIG_HOME), 'agency', 'root-keys')
  expect(existsSync(keys) && readdirSync(keys, { recursive: true }).length).toBeGreaterThan(0)
  expect(String(node.env.HOME)).not.toBe(process.env.HOME)
})

