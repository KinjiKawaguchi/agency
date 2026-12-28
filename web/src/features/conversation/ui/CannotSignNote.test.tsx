import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { renderApp } from '@/test/render'
import { createTestNode, TEST_DEVICE, testKeyStore } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
const note = (): HTMLElement | null => document.querySelector('.talk-cannot')
const inNote = (): ReturnType<typeof within> => within(note() as HTMLElement)
const toTheBrowsers = '/settings?item=browsers#add-to-orgs'

/** A browser that holds the test key, which the org lists nowhere, and that has already asked to be added. */
async function askedNode(): Promise<ReturnType<typeof createMockNode>> {
  const node = createMockNode({ conversations: true })
  await createApiClient((request) => node.handle(request)).calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: TEST_DEVICE.publicKey })
  return node
}

describe('why the box to write to an agent cannot send', () => {
  it('says a browser that is not in the org, or was removed from it, is to be added there, with the way to the browsers', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: false })
    await waitFor(() => expect(note()).toHaveTextContent(/^This device cannot write here yet\. This device is not added in .+, or was removed from it\. Add it there to write to an agent\. What you wrote is kept\./))
    expect(inNote().getByRole('link', { name: 'Add this device' })).toHaveAttribute('href', toTheBrowsers)
    expect(note()).not.toHaveTextContent('asked to be added')
    expect(note()).toHaveClass('is-trouble')
    expect(inNote().getAllByRole('button').map((mark: HTMLElement) => mark.getAttribute('aria-label'))).toEqual(['This device cannot write here yet. Details'])
  })

  it('says the same in Japanese', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: false, locale: 'ja' })
    await waitFor(() => expect(note()).toHaveTextContent(/^このブラウザからは、まだ書けません。 ?このブラウザは、.+ に登録されていないか、.+ で登録を解除されています。.+ に登録すると、エージェントにメッセージを送れます。書いた内容は残してあります。/))
    expect(inNote().getByRole('link', { name: 'このブラウザを登録' })).toHaveAttribute('href', toTheBrowsers)
  })

  it('says a browser that asked waits for approval, and links to how it gets approved, not to asking again', async () => {
    renderApp({ path: PATH, node: await askedNode(), keyStore: testKeyStore() })
    await waitFor(() => expect(note()).toHaveTextContent(/^Waiting to be approved\. This device asked to be added in .+\. A device of that org has to approve it before you can write to an agent there\. What you wrote is kept\./))
    expect(inNote().getByRole('link', { name: 'How it gets approved' })).toHaveAttribute('href', toTheBrowsers)
    expect(inNote().queryByRole('link', { name: 'Add this device' })).not.toBeInTheDocument()
    expect(note()).not.toHaveTextContent('is not added')
    // To wait is no failure.
    expect(note()).not.toHaveClass('is-trouble')
  })

  it('says the same in Japanese', async () => {
    renderApp({ path: PATH, node: await askedNode(), keyStore: testKeyStore(), locale: 'ja' })
    await waitFor(() => expect(note()).toHaveTextContent(/^登録の承認を待っています。 ?このブラウザの .+ への登録は、承認を待っています。.+ に入っている、署名に使う別のブラウザかアプリで承認すると、エージェントにメッセージを送れます。書いた内容は残してあります。/))
    expect(inNote().getByRole('link', { name: '承認のしかた' })).toHaveAttribute('href', toTheBrowsers)
  })

  it.each([
    ['en', /^It is not known whether this device can write\. The node did not answer which devices are added, so it is not known whether this device can write to an agent\. Reload the page to ask again\. What you wrote is kept\.$/],
    ['ja', /^このブラウザから書けるか、分かりません。 ?このブラウザが登録されているか、ノードから読めませんでした。送れるかどうか分からないので、ページを開き直してください。書いた内容は残してあります。$/],
  ] as const)('says that it is not known whether the browser is added when the node did not answer the list of devices (%s)', async (locale, words) => {
    const node = createTestNode({ conversations: true })
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname === '/api/devices' && request.method === 'GET' ? Promise.resolve(new Response('{}', { status: 503 })) : node.handle(request)))
    renderApp({ path: PATH, node, client, enrolled: true, locale })
    await waitFor(() => expect(note()).toHaveTextContent(words))
    expect(note()).toHaveAttribute('role', 'status')
    expect(inNote().queryByRole('link')).not.toBeInTheDocument()
  })

  it('says nothing of it to a browser the org lists', async () => {
    renderApp({ path: PATH, node: createTestNode({ conversations: true }), enrolled: true })
    await userEvent.setup().type(await screen.findByRole('textbox', { name: 'Message to Lead' }), 'hello')
    await waitFor(() => expect(screen.getByRole('button', { name: /^Send \(/ })).toBeEnabled())
    expect(note()).toBeNull()
  })
})
