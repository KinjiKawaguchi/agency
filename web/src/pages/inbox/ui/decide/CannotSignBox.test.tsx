import { screen, waitFor, within } from '@testing-library/react'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { createApiClient } from '@/api/client'
import { settledDeviceKey } from '@/device/useDeviceKey'
import { createMockNode } from '@/mock/node'
import { memoryKeyStore, renderApp } from '@/test/render'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

const box = (): HTMLElement => document.querySelector('.doc-cannot-sign') as HTMLElement
const toBrowsers = '/settings?item=browsers#add-to-orgs'

/** A browser with a key that has asked to be added, and that no device of the org has approved yet. */
async function askedBrowser(): Promise<{ node: ReturnType<typeof createMockNode>; keyStore: ReturnType<typeof memoryKeyStore> }> {
  const node = createMockNode()
  const keyStore = memoryKeyStore()
  const held = await settledDeviceKey(keyStore)
  if (held.status !== 'ready') throw new Error('no key')
  await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: held.key.publicKey })
  return { node, keyStore }
}

describe('why the box to decide cannot send', () => {
  it('says a browser that asked waits for approval, and links to how it gets approved', async () => {
    renderApp({ path: PROPOSAL_OPEN, ...(await askedBrowser()) })
    await waitFor(() => expect(box()).toHaveTextContent(/^This device asked to be added in .+\. A device of that org has to approve it before you can decide or comment there\. What you wrote is kept\./))
    expect(within(box()).getByRole('link', { name: 'How it gets approved' })).toHaveAttribute('href', toBrowsers)
    expect(box()).not.toHaveTextContent('is not added')
    expect(screen.queryByRole('button', { name: /^Decide with|^Reply|^Comment/ })).not.toBeInTheDocument()
  })

  it('says the same in Japanese', async () => {
    renderApp({ path: PROPOSAL_OPEN, ...(await askedBrowser()), locale: 'ja' })
    await waitFor(() => expect(box()).toHaveTextContent(/^このブラウザの .+ への登録は、承認を待っています。.+ に入っている、署名に使う別のブラウザかアプリで承認すると、決めたりコメントしたりできます。書いた内容は残してあります。/))
    expect(within(box()).getByRole('link', { name: '承認のしかた' })).toHaveAttribute('href', toBrowsers)
  })

  it('says in Japanese that a browser that is not in the org may have been removed from it', async () => {
    renderApp({ path: PROPOSAL_OPEN, node: createMockNode(), enrolled: false, locale: 'ja' })
    await waitFor(() => expect(box()).toHaveTextContent(/^このブラウザは、.+ に登録されていないか、.+ で登録を解除されています。.+ に登録すると、決めたりコメントしたりできます。書いた内容は残してあります。/))
    expect(within(box()).getByRole('link', { name: 'このブラウザを登録' })).toHaveAttribute('href', toBrowsers)
  })
})
