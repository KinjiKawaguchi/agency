import type { Page } from '@playwright/test'

/** Only the list cannot report the team's policy. The node still receives the send, keeps the refusal and serves the conversation. */
export async function teamMissingFromList(page: Page): Promise<void> {
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents: [], unavailable: [{ org: 'acme', team: 'app' }] } }))
}
