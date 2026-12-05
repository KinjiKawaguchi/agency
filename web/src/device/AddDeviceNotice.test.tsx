import { screen } from '@testing-library/react'
import { createMockNode } from '../mock/node'
import { memoryKeyStore, renderApp } from '../test/render'

const NOTICE = 'This device is not added yet. To decide or comment, it has to be added.'

describe('the notice to add this device', () => {
  it('is on a screen that is not about devices, for a device that is not added', async () => {
    renderApp({ path: '/overview', node: createMockNode(), enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByText(NOTICE)).toBeInTheDocument()
  })

  it('is not on the devices screen, which has the way to add the device itself', async () => {
    renderApp({ path: '/devices', node: createMockNode(), enrolled: false, keyStore: memoryKeyStore() })
    expect(await screen.findByRole('button', { name: 'Add this device' })).toBeInTheDocument()
    expect(screen.queryByText(NOTICE)).not.toBeInTheDocument()
  })
})
