import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode } from './helpers'

// The chart of people and AI agents: units are areas that nest and fold, a card is a person or an AI agent, and a line means "reports to".

const LINES = '.pc-lines path'

test('draws the sample: areas inside areas, a line for each who reports to someone, and a head of several marked in each', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/org')
  await expect(page.locator('.pc .pc-card').first()).toBeVisible()
  await expect(page.locator('.pc-area')).toHaveCount(7)
  await expect(page.locator(LINES)).toHaveCount(5)
  // Each line starts at a card and ends at the one above it: inside the chart, and from below up.
  const chart = (await page.locator('.pc').boundingBox())!
  for (const line of await page.locator(LINES).all()) {
    const at = (await line.boundingBox())!
    expect(at.x).toBeGreaterThanOrEqual(chart.x - 1)
    expect(at.x + at.width).toBeLessThanOrEqual(chart.x + chart.width + 1)
    expect(at.y).toBeGreaterThanOrEqual(chart.y - 1)
    expect(at.height).toBeGreaterThan(0)
  }
  await expect(page.getByText('Heads 2 units')).toHaveCount(4)
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('a line reaches the cards it joins: its ends are on the card of who reports and the card of their manager', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/org')
  await expect(page.locator(LINES)).toHaveCount(5)
  const ends = await page.evaluate(() => {
    const root = document.querySelector('.pc') as HTMLElement
    const rootBox = root.getBoundingClientRect()
    const scale = rootBox.width / root.offsetWidth
    const cards = [...document.querySelectorAll<HTMLElement>('.pc-card')].map((card) => {
      const box = card.getBoundingClientRect()
      return { x: (box.left - rootBox.left) / scale, y: (box.top - rootBox.top) / scale, width: box.width / scale, height: box.height / scale }
    })
    return {
      cards,
      lines: [...document.querySelectorAll('.pc-lines path')].map((path) => {
        // The path is a move, then vertical and horizontal runs: follow it to its end.
        const tokens = (path.getAttribute('d') ?? '').match(/[MVH]|-?\d+(\.\d+)?/g)!
        let x = 0
        let y = 0
        let start = { x: 0, y: 0 }
        for (let at = 0; at < tokens.length; at += 1) {
          const command = tokens[at]
          if (command === 'M') {
            x = Number(tokens[at + 1])
            y = Number(tokens[at + 2])
            start = { x, y }
            at += 2
          } else if (command === 'V') {
            y = Number(tokens[at + 1])
            at += 1
          } else if (command === 'H') {
            x = Number(tokens[at + 1])
            at += 1
          }
        }
        return { startX: start.x, startY: start.y, endX: x, endY: y }
      }),
    }
  })
  // An end is on the middle of the top, bottom or side of a card: up from the top of who reports to the bottom of their manager, or straight across for two side by side.
  const onACard = (x: number, y: number): boolean =>
    ends.cards.some((card) => {
      const middleX = card.x + card.width / 2
      const middleY = card.y + card.height / 2
      const near = (a: number, b: number): boolean => Math.abs(a - b) < 2
      return (near(x, middleX) && (near(y, card.y) || near(y, card.y + card.height))) || (near(y, middleY) && (near(x, card.x) || near(x, card.x + card.width)))
    })
  for (const line of ends.lines) {
    expect(onACard(line.startX, line.startY), 'a line starts on a card').toBe(true)
    expect(onACard(line.endX, line.endY), 'a line ends on a card').toBe(true)
  }
})

test('folds a unit: what it holds and what waits in it stay, its inside and the lines of it go, and everything starts open', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/org')
  await expect(page.locator(LINES)).toHaveCount(5)
  await expect(page.getByRole('button', { name: /^Unfold (?!all)/ })).toHaveCount(0)
  const dev = page.getByRole('region', { name: 'Development', exact: true })
  await page.getByRole('button', { name: 'Fold Development' }).click()
  await expect(dev.getByText('7 requests waiting')).toBeVisible()
  await expect(dev.getByText('1 person, 2 agents')).toBeVisible()
  await expect(dev.locator('.pc-card')).toHaveCount(0)
  await expect(page.locator(LINES)).toHaveCount(3)
  await page.reload()
  await expect(page.getByRole('button', { name: 'Unfold Development' })).toBeVisible()
  await page.getByRole('button', { name: 'Unfold all' }).click()
  await expect(page.locator(LINES)).toHaveCount(5)
})

test('a large org lays out whole, fits the width, and every card and unit is in it', async ({ page, request }) => {
  await resetNode(request, { chart: 'large' })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/org')
  await expect(page.locator('.pc .pc-card').first()).toBeVisible()
  // Alice (and her copy in the org's own area), five department heads, and five people (a lead and four agents) in each of twenty teams.
  await expect(page.locator('.pc-card')).toHaveCount(2 + 5 + 5 * 4 * 5)
  await expect(page.locator('.pc-area')).toHaveCount(1 + 5 + 5 * 4)
  await expect(page.locator(LINES).first()).toBeAttached()
  expect(await pageScrollsSideways(page)).toBe(false)
  await page.getByRole('button', { name: 'Fit to width' }).click()
  const frame = page.locator('.oc-frame')
  expect(await frame.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true)
})

for (const format of ['SVG', 'PNG'] as const) {
  test(`downloads the whole chart as ${format}, the lines and the folded units in it`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize({ width: 1200, height: 800 })
    await page.goto('/org?theme=light')
    await expect(page.locator(LINES)).toHaveCount(5)
    await page.getByRole('button', { name: 'Fold Studio' }).click()
    const natural = await page.locator('.pc').evaluate((element) => ({ width: (element as HTMLElement).offsetWidth, height: (element as HTMLElement).offsetHeight }))
    const download = page.waitForEvent('download')
    await page.getByRole('button', { name: format }).click()
    const file = await download
    const bytes = readFileSync((await file.path()) ?? '')
    if (format === 'SVG') {
      const text = bytes.toString('utf8')
      expect(text).toContain('<foreignObject')
      expect((text.match(/<path /g) ?? []).length).toBe(await page.locator(LINES).count())
      expect(text).toContain('stroke:')
      expect(text).toContain('Development lead')
      expect(text).toContain(`height="${natural.height + 48}"`)
    } else {
      expect(bytes.subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a')
      const [width, height] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
      expect(width / height).toBeCloseTo((natural.width + 48) / (natural.height + 48), 1)
    }
  })
}

test('on a phone the areas are an indented list: no lines, who reports to whom in words, nothing wider than the screen', async ({ page, request }) => {
  await resetNode(request, { chart: 'large' })
  await page.setViewportSize({ width: 375, height: 800 })
  await page.goto('/org')
  await expect(page.locator('.pc .pc-card').first()).toBeVisible()
  await expect(page.locator('.pc-lines')).toBeHidden()
  expect(await pageScrollsSideways(page)).toBe(false)
  for (const card of await page.locator('.pc-card').all()) {
    const at = (await card.boundingBox())!
    expect(at.x).toBeGreaterThanOrEqual(0)
    expect(at.x + at.width).toBeLessThanOrEqual(375 + 0.5)
  }
  await expect(page.getByText('Reports to Head 1', { exact: true }).first()).toBeVisible()
  // The fold buttons are a finger's size.
  const toggle = (await page.getByRole('button', { name: 'Fold Department 1', exact: true }).boundingBox())!
  expect(toggle.height).toBeGreaterThanOrEqual(44)
})

test('reads in Japanese with the owner’s words, at a phone’s width too', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 390, height: 800 })
  await page.goto('/org?lang=ja')
  await expect(page.getByText('組織の長')).toBeVisible()
  await expect(page.getByText('2 つを兼務').first()).toBeVisible()
  await expect(page.getByText('報告先: Alice').first()).toBeVisible()
  await expect(page.getByText('部長').first()).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('a node without the chart keeps the chart of departments and teams', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/org')
  await expect(page.locator('.orgchart .oc-node.agent').first()).toBeVisible()
  await expect(page.locator('.pc')).toHaveCount(0)
})

// The chart of every org: one area for each org, each drawn as that org's own chart is.

test('the chart of every org has an area for each org with its own chart and its own lines, and opens an org’s own chart', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', moreOrgs: true })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org')
  const areas = page.locator('.pc-orgarea')
  await expect(areas).toHaveCount(3)
  await expect(page.locator('.pc')).toHaveCount(3)
  await expect(areas.locator('.pc-orgtitle')).toHaveText(['Acme', 'Lab', 'Club'])
  // Each org's lines are its own: Acme's five, and three each for the Lab and the Club.
  await expect(areas.nth(0).locator(LINES)).toHaveCount(5)
  await expect(areas.nth(1).locator(LINES)).toHaveCount(3)
  await expect(areas.nth(2).locator(LINES)).toHaveCount(3)
  // A heading says what waits for the viewer where the node can say it, and that some teams could not be read where it cannot (Acme's sample has teams the mock node has no view of).
  await expect(areas.nth(1).locator('.pc-orgbar')).toContainText('1 request waits for you')
  await expect(areas.nth(0).locator('.pc-orgbar')).toContainText('Some teams could not be read')
  expect(await pageScrollsSideways(page)).toBe(false)
  await areas.nth(1).getByRole('link', { name: 'Open the chart of Lab' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Lab organization' })).toBeVisible()
  await expect(page.locator('.pc-orgarea')).toHaveCount(0)
})

test('the chart of every org fits the width, zooms, and downloads whole: every org, its lines and its names', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', moreOrgs: true })
  await page.setViewportSize({ width: 1000, height: 800 })
  await page.goto('/org?theme=light')
  await expect(page.locator(LINES)).toHaveCount(5 + 3 + 3)
  const percent = page.getByRole('button', { name: 'Actual size' })
  await page.getByRole('button', { name: 'Fit to width' }).click()
  const fitted = Number.parseInt((await percent.textContent()) ?? '0', 10)
  expect(fitted).toBeLessThanOrEqual(100)
  expect(await page.locator('.oc-frame').evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true)
  await page.getByRole('button', { name: 'Zoom in' }).click()
  expect(Number.parseInt((await percent.textContent()) ?? '0', 10)).toBeGreaterThan(fitted)
  await percent.click()
  const natural = await page.locator('.pc-all').evaluate((element) => ({ width: (element as HTMLElement).offsetWidth, height: (element as HTMLElement).offsetHeight }))
  const svgDownload = page.waitForEvent('download')
  await page.getByRole('button', { name: 'SVG' }).click()
  const svg = readFileSync((await (await svgDownload).path()) ?? '', 'utf8')
  for (const name of ['Acme', 'Lab', 'Club', 'Rhea', 'Gus', 'Development lead']) expect(svg).toContain(name)
  expect((svg.match(/<path /g) ?? []).length).toBe(5 + 3 + 3)
  expect(svg).toContain(`height="${natural.height + 48}"`)
  const pngDownload = page.waitForEvent('download')
  await page.getByRole('button', { name: 'PNG' }).click()
  const bytes = readFileSync((await (await pngDownload).path()) ?? '')
  expect(bytes.subarray(0, 8).toString('hex')).toBe('89504e470d0a1a0a')
  expect(bytes.readUInt32BE(16) / bytes.readUInt32BE(20)).toBeCloseTo((natural.width + 48) / (natural.height + 48), 1)
})

test('on a phone the orgs are one list: each in turn, no lines, nothing wider than the screen', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', moreOrgs: true })
  await page.setViewportSize({ width: 375, height: 800 })
  await page.goto('/org')
  await expect(page.locator('.pc-orgarea')).toHaveCount(3)
  await expect(page.locator('.pc-card').first()).toBeVisible()
  await expect(page.locator('.pc-lines').first()).toBeHidden()
  expect(await pageScrollsSideways(page)).toBe(false)
  // One under the other, in the order the node lists them.
  const tops = await page.locator('.pc-orgarea').evaluateAll((elements) => elements.map((element) => element.getBoundingClientRect().top))
  expect(tops).toEqual([...tops].sort((a, b) => a - b))
  for (const card of await page.locator('.pc-card').all()) {
    const at = (await card.boundingBox())!
    expect(at.x).toBeGreaterThanOrEqual(0)
    expect(at.x + at.width).toBeLessThanOrEqual(375 + 0.5)
  }
})

test('an org whose chart of people is not given to the viewer is drawn as its departments and teams, and the others as the chart of people', async ({ page, request }) => {
  await resetNode(request, { chart: 'partial', moreOrgs: true })
  await page.goto('/org')
  const club = page.getByRole('region', { name: 'Club' })
  await expect(club.locator('.orgchart')).toHaveCount(1)
  await expect(club.getByRole('alert')).toHaveCount(0)
  await expect(club.locator('.pc')).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'Lab' }).locator('.pc')).toHaveCount(1)
  await expect(page.getByRole('region', { name: 'Acme' }).locator('.pc')).toHaveCount(1)
})

test('the chart of every org reads in Japanese at a phone’s width', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', moreOrgs: true })
  await page.setViewportSize({ width: 390, height: 800 })
  await page.goto('/org?lang=ja')
  await expect(page.getByRole('link', { name: 'Lab の図を開く' })).toBeVisible()
  await expect(page.getByText('組織の長').first()).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
})

// The chart of people and AI agents is for an org the node says is in units (shape 2); any other org keeps the chart of departments and teams, with what its teams' runtimes say.

for (const [name, chart] of [['says shape 1', 'shape1'], ['says a shape of a later release (3)', 'shape3'], ['says no shape', 'noShape']] as const) {
  test(`a node that ${name} for the org keeps the chart of departments and teams, with the agents of its teams`, async ({ page, request }) => {
    await resetNode(request, { chart })
    await page.goto('/org')
    await expect(page.locator('.orgchart .oc-node.agent').first()).toBeVisible()
    await expect(page.locator('.pc')).toHaveCount(0)
  })

  test(`a node that ${name} for its orgs keeps the chart of every org as boxes in a tree`, async ({ page, request }) => {
    await resetNode(request, { chart, moreOrgs: true })
    await page.goto('/org')
    await expect(page.locator('.orgchart.all .oc-node.team').first()).toBeVisible()
    await expect(page.locator('.pc-all')).toHaveCount(0)
  })
}

// The chart is one recursive view: a click on any node focuses it in the same chart, the address names the focus, and the way back up is a breadcrumb.

const WAY = 'nav[aria-label="Where you are in the chart"]'

test('the chart of people: every org, an org, a unit, a team, and back up by the breadcrumb, always the same chart', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', moreOrgs: true })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org')
  await expect(page.locator('.pc-orgarea')).toHaveCount(3)
  await page.getByRole('link', { name: 'Open the chart of Acme' }).click()
  await expect(page).toHaveURL(/\/org\?org=acme$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Acme organization' })).toBeVisible()
  await expect(page.locator(`${WAY} li`)).toHaveText(['All organizations', 'Acme'])
  // A unit under the org: the same chart rooted at it, with its units below it and the lines and the fold of the chart.
  await page.getByRole('region', { name: 'Development', exact: true }).locator(':scope > .pc-head').getByRole('link', { name: 'Development' }).click()
  await expect(page).toHaveURL(/unit=dev$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Development' })).toBeVisible()
  await expect(page.locator(`${WAY} li`)).toHaveText(['All organizations', 'Acme', 'Product', 'Development'])
  await expect(page.getByRole('region', { name: 'Product', exact: true })).toHaveCount(0)
  await expect(page.getByRole('region', { name: 'App', exact: true })).toBeVisible()
  await expect(page.locator('.pc-lines path').first()).toBeAttached()
  // A team: its people and AI agents are the cards in it, and its pages are links on its heading.
  await page.getByRole('region', { name: 'App', exact: true }).locator(':scope > .pc-head').getByRole('link', { name: 'App' }).click()
  await expect(page).toHaveURL(/unit=app$/)
  await expect(page.getByRole('heading', { level: 1, name: 'App' })).toBeVisible()
  await expect(page.locator('.pc-card').filter({ hasText: 'App lead' })).toBeVisible()
  await expect(page.locator('nav[aria-label="Pages of this team"] a')).toHaveText(['Participants and work', 'Decisions', 'Evaluation'])
  await expect(page.getByRole('link', { name: 'Decisions' }).and(page.locator('nav[aria-label="Pages of this team"] a'))).toHaveAttribute('href', '/desk?team=acme%2Fapp')
  // Back up by the breadcrumb, a step at a time.
  await page.locator(WAY).getByRole('link', { name: 'Development' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Development' })).toBeVisible()
  await page.locator(WAY).getByRole('link', { name: 'Acme' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Acme organization' })).toBeVisible()
  await page.locator(WAY).getByRole('link', { name: 'All organizations' }).click()
  await expect(page.locator('.pc-orgarea')).toHaveCount(3)
  // The address is the focus: it is the same chart after a reload.
  await page.goto('/org?org=acme&unit=app')
  await expect(page.getByRole('heading', { level: 1, name: 'App' })).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('the chart of departments and teams: every org, an org, a department, a team, and back up, the same way', async ({ page, request }) => {
  await resetNode(request, { moreOrgs: true })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/org')
  await expect(page.locator('.orgchart.all')).toBeVisible()
  await page.getByRole('link', { name: /^Organization\s*Acme/ }).click()
  await expect(page).toHaveURL(/\/org\?org=acme$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Acme organization' })).toBeVisible()
  await page.getByRole('link', { name: /^Department\s*Engineering/ }).click()
  await expect(page).toHaveURL(/unit=engineering$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Engineering' })).toBeVisible()
  await expect(page.locator(`${WAY} li`)).toHaveText(['All organizations', 'Acme', 'Engineering'])
  await page.getByRole('link', { name: /^Team\s*App/ }).click()
  await expect(page).toHaveURL(/team=app$/)
  await expect(page.getByRole('heading', { level: 1, name: 'App' })).toBeVisible()
  await expect(page.locator(`${WAY} li`)).toHaveText(['All organizations', 'Acme', 'Engineering', 'App'])
  await expect(page.locator('.oc-node.agent').first()).toBeVisible()
  await expect(page.locator('nav[aria-label="Pages of this team"] a')).toHaveText(['Participants and work', 'Decisions', 'Evaluation'])
  await page.locator(WAY).getByRole('link', { name: 'Engineering' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Engineering' })).toBeVisible()
  await page.locator(WAY).getByRole('link', { name: 'Acme' }).click()
  await page.locator(WAY).getByRole('link', { name: 'All organizations' }).click()
  await expect(page.locator('.orgchart.all')).toBeVisible()
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('a unit’s fold button is big enough to press: 24px at a desktop’s width, 44px on a phone', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  for (const [width, least] of [[1280, 24], [375, 44]] as const) {
    await page.setViewportSize({ width, height: 900 })
    await page.goto('/org')
    await expect(page.locator('.pc-toggle').first()).toBeVisible()
    for (const toggle of await page.locator('.pc-toggle').all()) {
      const box = (await toggle.boundingBox())!
      expect(box.width, `${width}px wide`).toBeGreaterThanOrEqual(least)
      expect(box.height, `${width}px wide`).toBeGreaterThanOrEqual(least)
    }
  }
})
