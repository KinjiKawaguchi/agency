import { expect, test } from '@playwright/test'
import { startNode, type TestNode } from './harness'

// A browser that says its key is kept in `browser` is added only with the root key's presence (docs/protocol.md, "Key custody"): the node holds the
// add that the account key signed. The device is not added until then, and a node whose root key is in a plain file, the harness's default, does not
// sign it, and says why. This is the control of talk-reply.spec.ts, whose node keeps its root key under a passphrase and signs it. A run that needs a device able to decide asks without stating custody (`askWithoutStatingCustody`).
let node: TestNode

test.beforeAll(async () => {
  node = await startNode({ account: 'alice', label: 'Alice' })
})

test.afterAll(async () => {
  await node.stop()
})

test('a browser that states its custody is held for the root key, and not added by a node that cannot give the presence', async ({ page }) => {
  await page.goto(`${node.url}/devices`)
  await expect(page.getByText(/This browser says its key is kept in “browser”/)).toBeVisible()
  await page.getByRole('button', { name: 'Add this device' }).click()
  const code = (await page.getByLabel('Pairing code of this device').textContent()) ?? ''

  const approved = await node.approveDevice()
  expect(approved).toContain(code)
  expect(approved).toContain('waits for the owner of the root key')

  const signing = await node.signHeld()
  expect(signing).toContain('add device Browser for alice (browser key')
  expect(signing).toContain('Waits, not signed here')
  expect(node.agency('status')).toContain('1 change(s) wait for the root key')

  await page.reload()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  await expect(page.getByText(/This device is added\./)).toHaveCount(0)
})
