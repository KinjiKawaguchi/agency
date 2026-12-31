import { expect, test, type Page } from '@playwright/test'
import { askToBeAdded, askWithoutStatingCustody, expectThisDeviceAdded, startTalkingNode, type TestNode } from './harness'
import { teamMissingFromList } from './talkUnavailable'

// The talk list against a real node (#1804): the node lists `conversationSearch` and `conversationUnread`, searches what it keeps and answers the
// agent with the line around the match, and takes the read mark of an entry it holds.
//
// What the node keeps here is the account's own message. A reply is kept only for a message the node handed to the agent, which takes a key the team
// takes; the key this run adds is a `file` key (`askWithoutStatingCustody`), and a team never takes messages from one, so the node keeps the message
// as refused and the agent never answers. A reply, its count in each client and its read mark are talk-reply.spec.ts, on a node that adds a browser key.
const QUESTION = 'Where are we on the billing export?'

// The second test reads the message the first one wrote.
test.describe.configure({ mode: 'serial' })

let node: TestNode

test.beforeAll(async () => {
  node = await startTalkingNode({ account: 'alice', label: 'Alice' }, { talkWith: 'lead', label: 'Lead', reply: { text: 'On it.', afterSeconds: 1 }, custody: ['hardware'] })
})

test.afterAll(async () => {
  await node.stop()
})

const rowOfLead = (page: Page) => page.getByRole('list', { name: 'Agents' }).getByRole('listitem').filter({ hasText: 'Lead' })

async function writeToLead(page: Page): Promise<void> {
  await askWithoutStatingCustody(page)
  await page.goto(`${node.url}/devices`)
  const code = await askToBeAdded(page)
  expect(await node.approveDevice()).toContain(code)
  await page.reload()
  await expectThisDeviceAdded(page)
  await teamMissingFromList(page)
  await page.goto(`${node.url}/talk/acme/app/lead`)
  await page.getByRole('textbox', { name: 'Message to Lead' }).fill(QUESTION)
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(page.getByText(/^Not delivered\./)).toBeVisible({ timeout: 30_000 })
}

test('the node’s search lists the agent with the line that matched, and an empty search gives the list back', async ({ page, browser }) => {
  await writeToLead(page)
  // Another client of the same account: it searches what the node keeps, not what this browser holds.
  const other = await browser.newPage()
  try {
    const searches: string[] = []
    other.on('request', (one) => {
      if (one.url().endsWith('/api/conversations/search')) searches.push(one.postData() ?? '')
    })
    await other.goto(`${node.url}/talk`)
    await expect(rowOfLead(other)).toBeVisible()
    const field = other.getByRole('searchbox')
    await expect(field).toHaveAttribute('placeholder', 'Names, teams, messages')

    const search = other.waitForResponse((response) => response.url().endsWith('/api/conversations/search'))
    await field.fill('BILLING export')
    expect(await (await search).json()).toMatchObject({ agents: [{ talkWith: 'lead', last: { kind: 'message', state: 'refused' } }] })
    await expect(rowOfLead(other).locator('.talk-hit')).toHaveText(QUESTION)
    await expect(rowOfLead(other).getByRole('img', { name: 'A message was not delivered' })).toBeVisible()
    await expect(rowOfLead(other).locator('.talk-ago')).toHaveCount(0)
    expect(searches.map((body) => JSON.parse(body) as unknown)).toContainEqual({ q: 'BILLING export' })
    expect(other.url()).not.toContain('BILLING')

    // A match by the agent's name alone has no line of a message.
    await field.fill('lead')
    await expect(rowOfLead(other)).toBeVisible()
    await expect(rowOfLead(other).locator('.talk-hit')).toHaveCount(0)

    await field.fill('nothing anyone wrote')
    await expect(other.getByText('Nothing found')).toBeVisible()

    await field.fill('')
    await expect(rowOfLead(other)).toBeVisible()
    await expect(rowOfLead(other).locator('.talk-hit')).toHaveCount(0)
  } finally {
    await other.close()
  }
})

test('the node takes the read mark of the newest entry it holds, and the list shows no count it did not give', async ({ page }) => {
  const marks: Array<{ body: unknown; answer: Promise<unknown> }> = []
  page.on('response', (response) => {
    const request = response.request()
    if (request.method() === 'POST' && request.url().endsWith('/conversations/lead/read')) marks.push({ body: request.postDataJSON() as unknown, answer: response.json().catch(() => response.status()) })
  })
  await page.goto(`${node.url}/talk/acme/app/lead`)
  await expect(page.getByText(QUESTION)).toBeVisible()
  await expect.poll(() => marks.length, { timeout: 10_000 }).toBeGreaterThan(0)
  const conversation = (await (await page.request.get(`${node.url}/api/orgs/acme/teams/app/conversations/lead`)).json()) as { entries: Array<{ id: string }> }
  const newest = conversation.entries.at(-1)?.id
  expect(marks[0]?.body).toEqual({ through: newest })
  expect(await marks[0]?.answer).toEqual({ unread: 0 })

  await page.goto(`${node.url}/talk`)
  await expect(rowOfLead(page)).toBeVisible()
  await expect(rowOfLead(page).locator('.talk-unread')).toHaveCount(0)
})
