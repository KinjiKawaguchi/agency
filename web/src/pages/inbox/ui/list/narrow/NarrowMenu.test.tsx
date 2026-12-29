import { act, fireEvent, render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import { openMenu } from '@/test/inboxMenus'
import { NarrowMenu } from './NarrowMenu'
import { onDemand } from '@/shared/lib/loading'

// How often files are asked for again by themselves is in askAgain.test.ts: here each load is one try.
vi.mock('@/shared/lib/loading/askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

const Shown = () => <p>What the menu shows</p>

/** A menu whose files come, or do not, when the test says so: each load is one more of `loads`. */
function draw() {
  const loads: Array<{ arrive: () => void; fail: () => void }> = []
  const part = onDemand(() => new Promise<typeof Shown>((resolve, reject) => loads.push({ arrive: () => resolve(Shown), fail: () => reject(new TypeError('not loaded')) })))
  render(
    <I18nProvider initial="en">
      <NarrowMenu icon="filter" label="Filter" isOn={false} part={part}>
        {(Part) => <Part />}
      </NarrowMenu>
    </I18nProvider>,
  )
  const end = (index: number, how: 'arrive' | 'fail') =>
    act(async () => {
      loads[index]?.[how]()
      await new Promise((resolve) => setTimeout(resolve))
    })
  return { loads, end }
}

const button = () => screen.getByRole('button', { name: 'Filter' })

describe('the files of a menu', () => {
  it('are not asked for before the button is, and stand in the open menu as loading until they are here', async () => {
    const { loads, end } = draw()
    expect(loads).toHaveLength(0)
    const menu = openMenu('Filter')
    expect(loads).toHaveLength(1)
    expect(menu.getByRole('status')).toHaveTextContent('Loading')
    await end(0, 'arrive')
    expect(menu.getByText('What the menu shows')).toBeInTheDocument()
    expect(menu.queryByRole('status')).toBeNull()
  })

  it.each([
    ['pointed at', () => fireEvent.pointerEnter(button())],
    ['focused', () => fireEvent.focus(button())],
  ])('are asked for once the button is %s, and only once with the press after it', async (_how, warm) => {
    const { loads, end } = draw()
    warm()
    expect(loads).toHaveLength(1)
    const menu = openMenu('Filter')
    await end(0, 'arrive')
    expect(loads).toHaveLength(1)
    expect(menu.getByText('What the menu shows')).toBeInTheDocument()
  })

  it('that did not come are said in the menu, and asked for again at the next press', async () => {
    const { loads, end } = draw()
    const menu = openMenu('Filter')
    await end(0, 'fail')
    expect(menu.getByRole('alert')).toHaveTextContent('This part could not be loaded.')
    fireEvent.click(button())
    expect(loads).toHaveLength(2)
    expect(menu.queryByRole('alert')).toBeNull()
    await end(1, 'arrive')
    expect(menu.getByText('What the menu shows')).toBeInTheDocument()
  })

  it('can be asked for again in the menu, which offers to load the page again after a second time', async () => {
    const { loads, end } = draw()
    const menu = openMenu('Filter')
    await end(0, 'fail')
    fireEvent.click(menu.getByRole('button', { name: 'Load again' }))
    expect(loads).toHaveLength(2)
    await end(1, 'fail')
    expect(menu.getByRole('alert')).toHaveTextContent('This part could not be loaded.')
    expect(menu.getByRole('button', { name: 'Reload' })).toBeInTheDocument()
  })
})
