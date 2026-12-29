import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut, trackErrors, type NodeOptions } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const
const WORDS = {
  en: { plugins: 'Plugins of this node', key: 'Recovery key of Acme', show: 'Show the steps' },
  ja: { plugins: 'このノードのプラグイン', key: 'Acmeのリカバリーキー', show: '手順を見る' },
} as const
const RECOVERY = [
  { name: 'none', node: { recoveryKey: 'none' } },
  { name: 'made', node: {} },
  { name: 'again', node: {} },
  { name: 'started', node: { recovery: true } },
] as const satisfies ReadonlyArray<{ name: string; node: NodeOptions }>

// These tests are of the pages alone; the worker has its own (pwa.spec.ts).
test.use({ serviceWorkers: 'block' })

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const lang of ['en', 'ja'] as const) {
  const words = WORDS[lang]
  for (const theme of ['light', 'dark'] as const) {
    for (const { name, ...size } of VIEWPORTS) {
      test(`the plugins in ${theme} at ${name} width (${lang})`, async ({ page, request }) => {
        await resetNode(request, { plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })
        await page.setViewportSize(size)
        await page.goto(`/org?page=plugins&lang=${lang}&theme=${theme}`)
        const list = page.getByRole('region', { name: words.plugins })
        await expect(list.getByRole('switch')).toHaveCount(3)
        await expect(list.locator('.plugin-broken')).toHaveCount(1)
        expect(await pageScrollsSideways(page)).toBe(false)
        expect(await stickingOut(page)).toEqual([])
        await screenshot(page, { path: `${DIRECTORY}/org-plugins-${theme}-${name}-${lang}.png`, fullPage: true, animations: 'disabled' })
      })

      for (const state of RECOVERY) {
        test(`the recovery key (${state.name}) in ${theme} at ${name} width (${lang})`, async ({ page, request }) => {
          // Standing still, the picture is the same in every run.
          await page.emulateMedia({ reducedMotion: 'reduce' })
          await resetNode(request, state.node)
          await page.setViewportSize(size)
          await page.goto(`/org?page=recoveryKey&lang=${lang}&theme=${theme}`)
          await expect(page.getByRole('region', { name: words.key })).toBeVisible()
          if (state.name === 'again') await page.getByRole('button', { name: words.show }).click()
          await expect(page.locator('.rp')).toBeVisible()
          expect(await pageScrollsSideways(page)).toBe(false)
          expect(await stickingOut(page)).toEqual([])
          await screenshot(page, { path: `${DIRECTORY}/org-recovery-${state.name}-${theme}-${name}-${lang}.png`, fullPage: true, animations: 'disabled' })
        })
      }
    }
  }
}
