import { expect, test } from '@playwright/test'
import { askWithoutStatingCustody, startNode, type TestNode } from './harness'

// The smallest run against a real node: a request that the team's runtime lists is answered from the browser, and the runtime is told. It proves the
// parts that every longer run stands on: the node and the web client it embeds, a browser that is added as a device (the person's `y` at the node's
// terminal), the stand-in runtime, and a signed decision that goes through the node's outbox to the runtime.
let node: TestNode

test.beforeAll(async () => {
  node = await startNode(
    { account: 'alice', label: 'Alice' },
    {
      'requests.json': [
        {
          id: 'r-20261124-110000-a1b2',
          kind: 'question',
          title: 'Which database should the app use?',
          context: 'The team needs one before the next release.',
          from: 'lead',
          createdAt: '2026-11-24T11:00:00Z',
          blocks: [],
          options: [
            { key: 'postgres', text: 'Postgres', isRecommended: true },
            { key: 'sqlite', text: 'SQLite', isRecommended: false },
          ],
          answerWith: { kind: 'answer', target: 'r-20261124-110000-a1b2' },
        },
      ],
    },
  )
})

test.afterAll(async () => {
  await node.stop()
})

test('a request of the runtime is answered from the browser through the node, and the runtime is told', async ({ page }) => {
  await askWithoutStatingCustody(page)
  await page.goto(`${node.url}/devices`)
  await page.getByRole('button', { name: 'Add this device' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  const code = (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
  expect(await node.approveDevice()).toContain(code)
  await page.reload()
  await expect(page.getByText(/This device is added\./)).toBeVisible()

  await page.goto(`${node.url}/desk`)
  await expect(page.getByRole('heading', { level: 2, name: 'Which database should the app use?' })).toBeVisible()
  const paper = page.getByRole('article')
  await paper.locator('label.inbox-option').filter({ hasText: 'Postgres' }).click()
  await paper.getByRole('button', { name: 'Reply with “Postgres”' }).click()
  // The confirmation comes before the key signs: nothing is sent until it is confirmed.
  await page.getByRole('dialog', { name: 'Send this?' }).getByRole('button', { name: 'Sign and send' }).click()

  await expect.poll(() => node.recorded('decisions.jsonl'), { timeout: 20_000 }).toHaveLength(1)
  expect(node.recorded('decisions.jsonl')[0]).toMatchObject({ kind: 'answer', target: 'r-20261124-110000-a1b2', by: 'alice', payload: { choice: 'postgres' } })
})
