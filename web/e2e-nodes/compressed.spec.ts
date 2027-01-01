import { expect, test } from '@playwright/test'
import { startNode, type TestNode } from './harness'

// What the node sends compressed, seen by a real browser: the built scripts and style sheets, which are the same for everybody, and nothing that carries a token or anything of an account.
let node: TestNode

test.beforeAll(async () => {
  node = await startNode({ account: 'alice', label: 'Alice' })
})

test.afterAll(async () => {
  await node.stop()
})

test('the scripts and style sheets come compressed, the page and the answers of the API do not', async ({ page }) => {
  const seen: Array<{ path: string; encoding: string | undefined; vary: string | undefined }> = []
  page.on('response', (response) => {
    const headers = response.headers()
    seen.push({ path: new URL(response.url()).pathname, encoding: headers['content-encoding'], vary: headers['vary'] })
  })
  await page.goto(`${node.url}/desk`)
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toBeVisible()
  await expect.poll(() => seen.some(({ path }) => path.startsWith('/api/'))).toBe(true)

  const isBuilt = (path: string): boolean => /^\/assets\/.+\.(?:js|css)$/.test(path)
  const built = seen.filter(({ path }) => isBuilt(path))
  expect(built.some(({ path }) => path.endsWith('.js')) && built.some(({ path }) => path.endsWith('.css'))).toBe(true)
  expect(built.filter(({ encoding, vary }) => encoding !== 'gzip' || vary !== 'accept-encoding')).toEqual([])
  expect(seen.map(({ path }) => path)).toContain('/desk')
  expect(seen.filter(({ path, encoding }) => !isBuilt(path) && encoding !== undefined)).toEqual([])
})
