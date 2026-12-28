import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { deviceKeyOf, generateKeyPair } from '@/device/deviceKey'
import { deviceIdOf } from '@/device/fingerprint'

const other = await deviceKeyOf(await generateKeyPair())
const OTHER_ID = deviceIdOf(other.pairingCode)
const withLaptop = (deviceOrgs?: string[]) => createTestNode({ ...(deviceOrgs === undefined ? {} : { deviceOrgs }), devices: [{ id: OTHER_ID, label: 'Work laptop', publicKey: other.publicKey }] })
const CHANGES = '/api/devices/changes'
const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const listedBy = async (node: ReturnType<typeof createTestNode>): Promise<Array<[string, string[]]>> =>
  (await createApiClient((request) => node.handle(request)).devices()).orgs.map((one) => [one.org, one.devices.map((device) => device.label)])
const confirmRemoval = async (user: ReturnType<typeof userEvent.setup>, name = 'Remove this device') => {
  const button = await screen.findByRole('button', { name })
  await waitFor(() => expect(button).toBeEnabled())
  await user.click(button)
}
const NOT_KNOWN = 'The node’s answer did not come back, so it is not known whether the removal took effect. The list shows the devices as they are now.'
const REMOVED = 'Work laptop is removed. It can never sign again.'

/** What the node does with the nth change (from 0): `apply` takes it and answers, `applyLost` takes it and the answer is lost, `lost` loses it unread, `down` answers 503 without taking it. */
type Turn = 'apply' | 'applyLost' | 'lost' | 'down' | 'refuse' | 'deliver'
const clientFor = (node: ReturnType<typeof createTestNode>, turns: readonly Turn[], { listFailsAfter = false, onChange = () => {} } = {}) => {
  let sent = 0
  return createApiClient(async (request) => {
    if (pathOf(request) === CHANGES) {
      const turn = turns[sent] ?? 'apply'
      sent += 1
      onChange()
      if (turn === 'lost') throw new TypeError('Failed to fetch')
      if (turn === 'down') return json({ error: 'down' }, 503)
      if (turn === 'refuse') return json({ error: 'The root refused it.' }, 409)
      if (turn === 'deliver') return json({ outcome: 'delivered' })
      const answer = await node.handle(request)
      if (turn === 'applyLost') throw new TypeError('Failed to fetch')
      return answer
    }
    if (listFailsAfter && sent > 0 && pathOf(request) === '/api/devices') return json({ error: 'down' }, 503)
    return node.handle(request)
  })
}
const removeLaptop = async (node: ReturnType<typeof createTestNode>, client: ReturnType<typeof createApiClient>, locale?: 'ja') => {
  const user = userEvent.setup()
  renderApp({ path: '/devices', node, client, enrolled: true, ...(locale === undefined ? {} : { locale }) })
  await user.click(await screen.findByRole('button', { name: locale === 'ja' ? 'Work laptopの登録を解除' : 'Remove Work laptop' }))
  await confirmRemoval(user, locale === 'ja' ? 'このブラウザの登録を解除' : undefined)
}

describe('a removal whose answer or list read did not come back', () => {
  it('a removal the node took but whose answer was lost is not said to have failed', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['applyLost']))
    await waitFor(async () => expect(await listedBy(node)).toEqual([['acme', ['Browser']]]))
    // The list read again no longer has the device: it is removed.
    expect(await screen.findByText(REMOVED)).toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
    expect(screen.queryByText(NOT_KNOWN)).not.toBeInTheDocument()
  })

  it('an applied removal is not said to be removed when the list cannot be read again', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['apply'], { listFailsAfter: true }))
    expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
    expect(screen.queryByText(REMOVED)).not.toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
  })

  it('says it is not known, not failed, when the answer was lost and the list still has the device', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['lost']))
    expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
    expect(screen.queryByText(REMOVED)).not.toBeInTheDocument()
  })

  it('says it is not known when the node could not answer (5xx) and the list still has the device', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['down']))
    expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
  })

  it('says it is not known when neither the answer nor the list came back', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['lost'], { listFailsAfter: true }))
    expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
    expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
  })

  it('still says it could not be removed when the node refused the only change', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['refuse']))
    // Nothing was taken: the failure is said as the removal's own, not as a line under a removal that went on.
    expect(await screen.findByText('Could not remove the device. The node did not accept it: “The root refused it.”')).toHaveAttribute('role', 'alert')
    expect(screen.queryByText(NOT_KNOWN)).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    const node = withLaptop()
    await removeLaptop(node, clientFor(node, ['lost']), 'ja')
    expect(await screen.findByText('ノードの答えが届かなかったため、登録を解除できたかどうか分かりません。一覧は、いまの状態を示しています。')).toBeInTheDocument()
  })

  describe('in several orgs', () => {
    it('keeps the org the device left when the next org’s answer did not come back', async () => {
      const node = withLaptop(['acme', 'club'])
      await removeLaptop(node, clientFor(node, ['apply', 'lost']))
      expect(await screen.findByText('Work laptop is removed from acme. It can never sign there again.')).toBeInTheDocument()
      expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
      expect(screen.queryByText(/Could not remove the device/)).not.toBeInTheDocument()
    })

    it('does not try the next org after a change whose answer did not come back', async () => {
      const node = withLaptop(['acme', 'club'])
      let changes = 0
      await removeLaptop(node, clientFor(node, ['lost'], { onChange: () => { changes += 1 } }))
      expect(await screen.findByText(NOT_KNOWN)).toBeInTheDocument()
      expect(changes).toBe(1)
      expect((await listedBy(node)).every(([, labels]) => labels.includes('Work laptop'))).toBe(true)
    })

    it('keeps the org the device left when the next org refused, and says the refusal', async () => {
      const node = withLaptop(['acme', 'club'])
      await removeLaptop(node, clientFor(node, ['apply', 'refuse']))
      expect(await screen.findByText('Work laptop is removed from acme. It can never sign there again.')).toBeInTheDocument()
      expect(await screen.findByText('Could not remove the device. The node did not accept it: “The root refused it.”')).toBeInTheDocument()
    })

    it('says both where the device is removed and where the removal was handed on', async () => {
      const node = withLaptop(['acme', 'club'])
      await removeLaptop(node, clientFor(node, ['apply', 'deliver']))
      expect(await screen.findByText('Work laptop is removed from acme. It can never sign there again.')).toBeInTheDocument()
      expect(await screen.findByText('Handed to the root key’s node. The list shows it once this node has caught up.')).toBeInTheDocument()
      expect(screen.queryByText(REMOVED)).not.toBeInTheDocument()
    })
  })
})
