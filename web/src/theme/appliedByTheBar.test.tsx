import { screen } from '@testing-library/react'
import { renderApp } from '../test/render'

afterEach(() => {
  window.localStorage.removeItem('agency.theme')
  document.documentElement.removeAttribute('data-theme')
})

describe('the color the viewer chose', () => {
  it('is applied to every page by the bar, not only where the settings row is open', async () => {
    window.localStorage.setItem('agency.theme', 'dark')
    renderApp({ path: '/overview' })
    await screen.findByRole('heading', { level: 1, name: 'Overview' })
    expect(document.documentElement.dataset.theme).toBe('dark')
  })
})
