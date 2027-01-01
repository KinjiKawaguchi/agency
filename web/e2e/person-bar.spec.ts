import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

const executablePath = process.env.AGENCY_CHROMIUM_PATH
test.use({ launchOptions: { ...(executablePath === undefined ? {} : { executablePath }), ignoreDefaultArgs: ['--hide-scrollbars'] } })

// The times below are read in this zone, whatever the machine's own is.
test.use({ timezoneId: 'UTC' })

const DIRECTORY = 'e2e-screenshots'
/** The state says since when it holds, and in English the hours from 10 to 12 make it a digit longer than the others. */
const LONG_TIME = '2027-01-01T12:58:00.000Z'
const SHORT_TIME = '2027-01-01T21:50:00.000Z'

/** The team's view says its agent at work, `lead`, is this agent of the org, and the node lists a conversation with it: the bar then holds all it can. It is at work since a time the test gives, so the bar is as wide at every hour. */
async function atWorkWithAChat(page: Page, id: string, label: string, { waitsForViewer = false, since = LONG_TIME } = {}): Promise<void> {
  await page.route('**/api/orgs/acme/teams/*/view', async (route) => {
    const answer = await (await route.fetch()).json()
    const people = answer.view.people.map((person: { id: string }) => (person.id === 'lead' ? { ...person, since } : person))
    const view = { ...answer, view: { ...answer.view, people } }
    await route.fulfill({ json: { ...view, agentParties: [{ name: 'lead', id }], ...(waitsForViewer ? { waitingOnViewer: ['lead'] } : {}) } })
  })
  const agent = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label, isAwaitingReply: false, orgAgent: id }
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents: [agent], unavailable: [] } }))
}

/** The pairs of parts of the bar that lie over each other. What is cut at the edge of its line counts only as far as it is drawn. */
function overlaps(page: Page): Promise<string[]> {
  return page.locator('.unit-head').evaluate((head) => {
    const drawn = [...head.children].filter((part) => part.getBoundingClientRect().width > 0)
    const found: string[] = []
    drawn.forEach((left, index) => {
      const next = drawn[index + 1]
      if (next !== undefined && left.getBoundingClientRect().right > next.getBoundingClientRect().left + 0.5) found.push(`${left.className} over ${next.className}`)
    })
    return found
  })
}

/** Whether the words of their state are drawn whole, not cut at the edge of the line under the name. */
function isStateWhole(page: Page): Promise<boolean> {
  return page.locator('.person-where').evaluate((line) => {
    const states = [...line.querySelectorAll('.person-state')]
    return states.length > 0 && states.every((state) => state.getBoundingClientRect().right <= line.getBoundingClientRect().right + 0.5)
  })
}

/** How much of the nearest unit's name is not drawn, and the width the names above it still have. Measured and not rounded: a part of a pixel is no cut. */
function placeWidths(page: Page): Promise<{ lost: number; above: number }> {
  return page.locator('.place-line').evaluate((line) => {
    const [above, end] = ['.place-above', '.place-end'].map((part) => line.querySelector(part)!)
    const words = document.createRange()
    words.selectNodeContents(end!)
    const { left, right } = end!.getBoundingClientRect()
    return { lost: left + words.getBoundingClientRect().width - Math.min(right, line.getBoundingClientRect().right), above: above!.getBoundingClientRect().width }
  })
}

const CASES = [
  { who: 'an agent that heads its unit', path: '/org/acme/app?person=app-lead', id: 'app-lead', label: 'App lead' },
  { who: 'an agent that heads another unit too', path: '/org/acme/dev?person=dev-lead', id: 'dev-lead', label: 'Development lead' },
] as const

test('the head badge stays beside a short name and path at both widths', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.goto('/org/acme/product?person=alice&lang=en')
  const bar = page.locator('.unit-head')
  const badge = bar.locator('.unit-badge')
  await expect(badge).toBeVisible()
  await expect(bar.locator('.place-line')).toBeVisible()
  await expect(bar.locator('[data-slot="info"]')).toHaveCount(0)
  await page.evaluate(() => document.fonts.ready)
  for (const width of [1280, 390]) {
    await page.setViewportSize({ width, height: 844 })
    const name = await bar.locator('.unit-title').evaluate((title) => {
      const { top, height } = title.getBoundingClientRect()
      const right = Math.max(...Array.from(title.querySelectorAll('h2, .place-line'), (line) => {
        const range = document.createRange()
        range.selectNodeContents(line)
        return range.getBoundingClientRect().right
      }))
      return { right, middle: top + height / 2 }
    })
    const mark = await badge.evaluate((element) => {
      const { left, top, height } = element.getBoundingClientRect()
      return { left, middle: top + height / 2 }
    })
    expect(mark.left - name.right).toBeGreaterThanOrEqual(9)
    expect(mark.left - name.right).toBeLessThanOrEqual(11)
    expect(Math.abs(mark.middle - name.middle)).toBeLessThan(3)
  }
})

async function nameAppLead(page: Page, label: string) {
  await page.route('**/api/orgs/acme/chart', async (route) => {
    const chart = await (await route.fetch()).json()
    const members = chart.members.map((member: { id: string }) => member.id === 'app-lead' ? { ...member, label } : member)
    await route.fulfill({ json: { ...chart, members } })
  })
}

test('a long name gives way before the badge and the chat button on a phone', async ({ page, request }) => {
  const label = 'Application development and operations lead'
  await resetNode(request, { chart: 'sample', conversations: true, activity: true })
  await atWorkWithAChat(page, 'app-lead', label)
  await nameAppLead(page, label)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?person=app-lead&lang=ja')
  const bar = page.locator('.unit-head')
  await expect(bar.locator('.person-talk')).toBeVisible()
  const name = bar.getByRole('heading', { name: label })
  await expect(name).toHaveAttribute('title', label)
  expect(await name.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true)
  const badge = bar.locator('.unit-badge')
  await expect(badge).toBeVisible()
  expect(await badge.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  expect(await overlaps(page)).toEqual([])
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('the agent settings button wraps a name with no spaces on a narrow phone', async ({ page, request }) => {
  const label = 'ApplicationDevelopmentAndOperationsLead'
  await resetNode(request, { chart: 'sample' })
  await nameAppLead(page, label)
  await page.setViewportSize({ width: 320, height: 740 })
  await page.goto('/org/acme/app?person=app-lead&lang=en')
  const button = page.getByRole('button', { name: `Settings of ${label}`, exact: true })
  await expect(button).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  expect(await pageScrollsSideways(page)).toBe(false)
  expect(await button.evaluate(el => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)).toBe(true)
})

test('keeps the nearest team and both states at 390px', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, activity: true })
  await atWorkWithAChat(page, 'app-lead', 'App lead', { waitsForViewer: true })
  await page.route('**/api/orgs/acme/chart', async (route) => {
    const chart = await (await route.fetch()).json()
    const units = chart.units.map((unit: { id: string }) => unit.id === 'product' ? { ...unit, label: 'プロダクト' } : unit)
    await route.fulfill({ json: { ...chart, units } })
  })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?person=app-lead&lang=ja')
  await expect(page.locator('.person-state')).toHaveText(['エージェント · あなたの返信待ち', '作業中'])
  await page.evaluate(() => document.fonts.ready)
  const team = page.locator('.person-where .place-end')
  await expect(team).toHaveText('App')
  expect(await team.evaluate((node) => {
    const bounds = node.getBoundingClientRect()
    const link = node.closest('.place-line')!.getBoundingClientRect()
    return node.scrollWidth <= node.clientWidth && bounds.right <= link.right
  })).toBe(true)
  expect(await isStateWhole(page)).toBe(true)
  await expect(page.locator('.person-where .place-above > .place-name').first()).toBeHidden()
  const gap = await team.evaluate((node) => {
    const state = node.closest('.person-where')!.querySelector('.person-state')!
    return state.getBoundingClientRect().left - node.getBoundingClientRect().right
  })
  expect(gap).toBeGreaterThanOrEqual(4)
  expect(await pageScrollsSideways(page)).toBe(false)
})

const TIMES = [
  { locale: 'en', since: SHORT_TIME, said: 'Agent · Working since 9:50 PM' },
  { locale: 'en', since: LONG_TIME, said: 'Agent · Working since 12:58 PM' },
  { locale: 'ja', since: LONG_TIME, said: 'エージェント · 作業中 12:58 から' },
] as const

for (const { locale, since, said } of TIMES)
  test(`names the nearest unit whole beside one state on a phone, and cuts the names above it: ${said}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true, activity: true })
    await atWorkWithAChat(page, 'app-lead', 'App lead', { since })
    await page.goto(`/org/acme/app?person=app-lead&lang=${locale}`)
    await expect(page.locator('.person-state')).toHaveText([said])
    await page.evaluate(() => document.fonts.ready)
    await expect(page.locator('.place-end')).toHaveText('App')
    for (const width of [360, 390, 430]) {
      await page.setViewportSize({ width, height: 844 })
      const { lost, above } = await placeWidths(page)
      // In the widest fonts there is no room at 360 px even for this one name, and nothing is left of those above it then.
      if (width > 360 || above > 0.5) expect(lost).toBeLessThanOrEqual(0.5)
      expect(await isStateWhole(page)).toBe(true)
      expect(await pageScrollsSideways(page)).toBe(false)
    }
  })

test('the end of an agent’s page can scroll above the floating chat button', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, activity: true })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?person=app-lead&lang=ja')
  const permissions = page.locator('.person-body').getByRole('region', { name: '権限', exact: true })
  await expect(permissions).toBeVisible()
  const chat = page.locator('.tw-pill')
  await expect(chat).toBeVisible()
  const last = permissions.getByRole('listitem').last()
  await expect.poll(async () => {
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
    const [group, button] = await Promise.all([last.boundingBox(), chat.boundingBox()])
    return Boolean(group && button && group.y + group.height <= button.y)
  }).toBe(true)
})

test('the path gives way to both states in the English agent bar at 320px', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, activity: true })
  await atWorkWithAChat(page, 'app-lead', 'App lead', { waitsForViewer: true })
  await page.setViewportSize({ width: 320, height: 740 })
  await page.goto('/org/acme/app?person=app-lead&lang=en')
  const bar = page.locator('.unit-head')
  await expect(bar.locator('.person-state')).toHaveText(['Agent · Needs your answer', 'Working'])
  await expect(bar.locator('.person-talk')).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  const checkStates = async () => {
    const protruding = await bar.locator('.person-where').evaluate((line) => {
      const edge = line.getBoundingClientRect().right
      return [...line.querySelectorAll('.person-state')].map((state) => {
        const words = document.createRange()
        words.selectNodeContents(state)
        return Math.max(0, state.getBoundingClientRect().right - edge, words.getBoundingClientRect().right - edge)
      })
    })
    for (const clipped of protruding) expect(clipped).toBeLessThanOrEqual(0.5)
    expect(await pageScrollsSideways(page)).toBe(false)
  }
  await checkStates()
  await bar.locator('.person-where').evaluate((line: HTMLElement) => line.style.setProperty('--text-note', '14px'))
  await checkStates()
  await bar.locator('.place-line').click()
  await expect(page.locator('.place-card:popover-open')).toBeVisible()
})

test('the place gives way to one state too in the English agent bar at 320px, and the state wraps before it is cut', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, activity: true })
  await atWorkWithAChat(page, 'app-lead', 'App lead')
  await page.setViewportSize({ width: 320, height: 740 })
  await page.goto('/org/acme/app?person=app-lead&lang=en')
  const line = page.locator('.person-where')
  await expect(line.locator('.person-state')).toHaveText(/^Agent · Working since /)
  await expect(page.locator('.person-talk')).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  // The words are as wide as the font makes them. Larger letters are too wide in every font.
  for (const size of ['12px', '16px']) {
    await line.evaluate((node: HTMLElement, value) => node.style.setProperty('--text-note', value), size)
    expect(await isStateWhole(page)).toBe(true)
    expect(await overlaps(page)).toEqual([])
    expect(await pageScrollsSideways(page)).toBe(false)
  }
  await line.locator('.place-line').click()
  await expect(page.locator('.place-card:popover-open')).toBeVisible()
})

for (const one of CASES) {
  for (const locale of ['en', 'ja'] as const) {
    test(`nothing in the bar lies over anything else on a phone, for ${one.who} that is at work and has a chat, in ${locale}`, async ({ page, request }) => {
      mkdirSync(DIRECTORY, { recursive: true })
      const errors = trackErrors(page)
      await resetNode(request, { chart: 'sample', conversations: true, activity: true })
      await atWorkWithAChat(page, one.id, one.label)
      await page.setViewportSize({ width: 390, height: 844 })
      await page.goto(`${one.path}&lang=${locale}`)
      await expect(page.locator('.person-state[data-state="working"]')).toBeVisible()
      await expect(page.locator('.person-talk')).toBeVisible()
      await expect(page.locator('.person-also')).toBeHidden()
      expect(await overlaps(page)).toEqual([])
      expect(await isStateWhole(page)).toBe(true)
      // The nearest unit is cut only once the names above it have given up all they can.
      const { lost, above } = await placeWidths(page)
      expect(lost <= 0.5 || above <= 0.5).toBe(true)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/person-bar-${one.id}-${locale}.png`, animations: 'disabled' })
      await page.setViewportSize({ width: 320, height: 740 })
      expect(await isStateWhole(page)).toBe(true)
      expect(await overlaps(page)).toEqual([])
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(errors()).toEqual([])
    })
  }
}
