import { screen, within } from '@testing-library/react'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const labels = (menu: HTMLElement): (string | null)[] => within(menu).getAllByRole('link').map((link) => link.textContent)

describe('the menus', () => {
  it('has four entries, in this order: the inbox, talk, the organization and settings', async () => {
    renderApp({ path: '/desk' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['Decisions', 'Talk', 'Organization', 'Settings'])
  })

  it('opens the organization at its first page, and lists its pages in a menu of its own', async () => {
    renderApp({ path: '/people' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'page')
    expect(within(main).getByRole('link', { name: 'Organization' }).getAttribute('href')).toBe('/org')
    const section = screen.getByRole('navigation', { name: 'Organization pages' })
    expect(labels(section)).toEqual(['Units', 'Participants and work', 'Overview', 'Costs', 'Evaluation', 'Live'])
    expect(within(section).getByRole('link', { name: 'Participants and work' })).toHaveAttribute('aria-current', 'page')
    expect(within(section).getByRole('link', { name: 'Units' })).not.toHaveAttribute('aria-current')
  })

  it('keeps Units current on the page of an org and of a unit under it', async () => {
    renderApp({ path: '/org/acme/dev', node: createTestNode({ chart: 'sample' }), enrolled: true })
    const section = await screen.findByRole('navigation', { name: 'Organization pages' })
    expect(within(section).getByRole('link', { name: 'Units' })).toHaveAttribute('aria-current', 'page')
  })

  it('keeps the organization current on the pages that have no entry of their own', async () => {
    renderApp({ path: '/costs' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Organization' })).toHaveAttribute('aria-current', 'page')
    expect(within(main).getByRole('link', { name: 'Settings' })).not.toHaveAttribute('aria-current')
  })

  it('has no menu of its own on an entry that is one page', async () => {
    renderApp({ path: '/settings' })
    const main = await screen.findByRole('navigation', { name: 'Main menu' })
    expect(within(main).getByRole('link', { name: 'Settings' })).toHaveAttribute('aria-current', 'page')
    expect(screen.queryByRole('navigation', { name: /pages$/ })).not.toBeInTheDocument()
  })

  it('reads in Japanese', async () => {
    renderApp({ path: '/org', locale: 'ja' })
    const main = await screen.findByRole('navigation', { name: 'メインメニュー' })
    expect(labels(main).map((text) => text?.replace(/\d+$/, ''))).toEqual(['インボックス', '会話', '組織', '設定'])
    expect(labels(screen.getByRole('navigation', { name: '組織のページ' }))).toEqual(['単位', 'メンバーの作業状況', 'チームの状況', '費用', '評価', 'ライブ'])
  })
})
