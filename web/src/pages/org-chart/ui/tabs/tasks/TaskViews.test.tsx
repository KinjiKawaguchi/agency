import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { ViewSwitch } from './TaskViews'

const show = (onView: (view: string) => void) => render(<I18nProvider initial="en"><ViewSwitch view="tree" onView={onView} /></I18nProvider>)

describe('the row of views', () => {
  afterEach(() => {
    Reflect.deleteProperty(Element.prototype, 'scrollIntoView')
  })

  it('brings the one that is chosen into sight, in a browser too that gives a pressed button no focus', () => {
    const scroll = vi.fn()
    Object.defineProperty(Element.prototype, 'scrollIntoView', { value: scroll, configurable: true, writable: true })
    const onView = vi.fn()
    show(onView)
    fireEvent.click(screen.getByRole('button', { name: 'List' }))
    expect(document.body).toHaveFocus()
    expect(onView).toHaveBeenCalledWith('list')
    expect(scroll.mock.contexts).toEqual([screen.getByRole('button', { name: 'List' })])
    expect(scroll).toHaveBeenCalledWith({ block: 'nearest', inline: 'nearest' })
  })

  it('stays on the view that is on when it is pressed', async () => {
    const onView = vi.fn()
    show(onView)
    await userEvent.click(screen.getByRole('button', { name: 'Tree' }))
    expect(onView).not.toHaveBeenCalled()
  })
})
