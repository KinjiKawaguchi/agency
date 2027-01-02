import { expect, test, type Page } from '@playwright/test'
import { askToBeAdded, expectCustodyStated, expectThisDeviceAdded, startTalkingNode, type TestNode } from './harness'

// An agent's reply against a real node (#2777): a browser that states its key is kept in `browser` is added by the root key, the team takes its
// message, the agent answers, and the node counts the reply and takes its read mark for the account, so that every client of it sees the same.
//
// The browser's key is added only with the root key's presence (docs/protocol.md, "Key custody"). This node keeps its org's root key under a
// passphrase, which `agency root-sign` asks for at the terminal: typing it is the presence, as it is for an owner whose root key is in a file under
// one. devices-held.spec.ts is the control: a root key in a plain file leaves the same device waiting.
//
// What `agency root-sign` printed after a passphrase was typed is never shown: each assertion on it asks whether it holds a line, and names that line.

// Fixed for this run: it keeps a root key in the run's temp root, which `stop` removes, and is no one's secret.
const PASSPHRASE = 'root passphrase of the acme run'
const WRONG_PASSPHRASE = 'a passphrase that opens nothing'
const QUESTION = 'Can you check the billing export?'
const REPLY = 'On it: the export runs tonight.'
// Long enough for the browser that wrote to leave the conversation before the reply is there, so that no client has read it yet.
const REPLY_AFTER_SECONDS = 5

// The second test writes from the browser the first one added: one page for both, since each test has a browser context of its own otherwise.
test.describe.configure({ mode: 'serial' })

let node: TestNode
let page: Page

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage()
  node = await startTalkingNode(
    { account: 'alice', label: 'Alice', rootPassphrase: PASSPHRASE },
    { talkWith: 'lead', label: 'Lead', reply: { text: REPLY, afterSeconds: REPLY_AFTER_SECONDS }, custody: ['hardware', 'browser'] },
  )
})

test.afterAll(async () => {
  await page.close()
  await node.stop()
})

const isWaiting = (): boolean => node.agency('status').includes('1 change(s) wait for the root key')
const isAdded = (): boolean => node.agency('status').includes('Device in acme: Browser')
const rowOfLead = (page: Page) => page.getByRole('list', { name: 'Agents' }).getByRole('listitem').filter({ hasText: 'Lead' })

/** The count of new replies on the row of the agent, read again until it is `expected`: a list reads the node at its own pace. */
async function expectCount(page: Page, expected: number): Promise<void> {
  await expect(async () => {
    await page.goto(`${node.url}/talk`)
    await expect(rowOfLead(page)).toBeVisible()
    const count = rowOfLead(page).locator('.talk-unread')
    if (expected === 0) await expect(count).toHaveCount(0, { timeout: 1_000 })
    else await expect(count).toHaveAttribute('title', expected === 1 ? '1 new reply' : `${expected} new replies`, { timeout: 1_000 })
  }).toPass({ timeout: 30_000 })
}

test('a browser that states its custody is added once the root key’s passphrase is typed, and a wrong passphrase leaves it waiting', async () => {
  await page.goto(`${node.url}/devices`)
  await expectCustodyStated(page)
  const code = await askToBeAdded(page)
  const approved = await node.approveDevice()
  expect(approved).toContain(code)
  expect(approved).toContain('waits for the owner of the root key')

  // Each passphrase it asks again is answered, so the run ends by the node giving up, not by a timeout.
  const refused = await node.signHeld('acme', WRONG_PASSPHRASE)
  expect(refused.includes('Not signed: the root key of acme did not sign'), 'root-sign says it did not sign with a wrong passphrase').toBe(true)
  expect(isWaiting(), 'the device still waits for the root key').toBe(true)
  expect(isAdded(), 'the device is not added').toBe(false)

  const signed = await node.signHeld()
  expect(signed.includes('Signed: add device "Browser" for alice (version '), 'root-sign signs the device with the passphrase').toBe(true)
  expect(isWaiting(), 'nothing waits for the root key').toBe(false)
  expect(isAdded(), 'the device is added').toBe(true)

  await page.reload()
  await expectThisDeviceAdded(page)
})

test('the agent’s reply is counted in every client of the account, and reading it in one takes the count away in the other', async ({ browser }) => {
  await page.goto(`${node.url}/talk/acme/app/lead`)
  await page.getByRole('textbox', { name: 'Message to Lead' }).fill(QUESTION)
  await page.getByRole('button', { name: 'Send' }).click()
  // The team took it: the node handed it to the agent, signed by this browser's key.
  await expect.poll(() => node.recorded('messages.jsonl').length, { timeout: 30_000 }).toBe(1)
  expect(node.recorded('messages.jsonl')[0]).toMatchObject({ to: 'lead', text: QUESTION })
  await page.goto(`${node.url}/talk`)

  // Another client of the same account: a browser context of its own, with no key and nothing of the first one's.
  const other = await browser.newPage()
  try {
    await expectCount(other, 1)
    await expectCount(page, 1)

    await page.goto(`${node.url}/talk/acme/app/lead`)
    await expect(page.getByText(REPLY)).toBeVisible()
    await expectCount(other, 0)
    await expectCount(page, 0)
    // A read reply leaves its time visible in a search result, with no delivery warning.
    await other.getByRole('searchbox').fill('export runs tonight')
    await expect(rowOfLead(other).locator('.talk-hit')).toHaveText(REPLY)
    await expect(rowOfLead(other).locator('.talk-ago')).toBeVisible()
    await expect(rowOfLead(other).getByRole('img', { name: 'A message was not delivered' })).toHaveCount(0)
  } finally {
    await other.close()
  }
})
