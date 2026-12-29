import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'

// The inbox's files do not come at any of the three tries, as when the connection goes: the next one is let through.
vi.mock('@/shared/lib/lazyPage', async (importOriginal) => {
  const real = await importOriginal<typeof import('@/shared/lib/lazyPage')>()
  let failures = 3
  const failingFirst: typeof real.loadOnce = (load) => real.loadOnce(() => (failures-- > 0 ? Promise.reject(new TypeError('Failed to fetch dynamically imported module')) : load()))
  return { ...real, loadOnce: failingFirst }
})

it('says, for the link of a notification, that the page could not be loaded, and opens the request it names once it is tried again', async () => {
  // React logs the failure that the page catches.
  vi.spyOn(console, 'error').mockImplementation(() => undefined)
  // Nothing answers either when the node is asked what it serves.
  vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('Failed to fetch')))
  renderApp({ path: '/desk?item=acme:app:r-20261124-110000-a1b2' })
  expect(await screen.findByText('Cannot connect to the home node.')).toBeInTheDocument()
  expect(screen.getByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Load again' }))
  expect(await screen.findByRole('heading', { level: 2, name: 'Which database should the app use in production?' })).toBeInTheDocument()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})
