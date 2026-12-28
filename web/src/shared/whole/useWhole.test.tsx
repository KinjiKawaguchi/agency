import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fireEvent, render, screen } from '@testing-library/react'
import { useWhole } from './useWhole'

const whole = (): string | undefined => document.documentElement.dataset.whole

/** A page with a part that can have the whole window, and the talk window beside it. */
function Page({ talk = 'is-docked' }: { talk?: string }) {
  const { toggle } = useWhole(true)
  return (
    <>
      <button type="button" onClick={() => toggle('page')}>
        Full screen
      </button>
      <input aria-label="Search" />
      <aside className={`tw-window ${talk}`}>
        <button type="button">In the talk window</button>
      </aside>
    </>
  )
}

const escapeAt = (target: Element): boolean => fireEvent.keyDown(target, { key: 'Escape' })
const enter = (): void => void fireEvent.click(screen.getByRole('button', { name: 'Full screen' }))

describe('Escape while a part of a page has the whole window', () => {
  it('is left to the open talk window where it is pressed in it, or where nothing has the keyboard', () => {
    render(<Page />)
    enter()
    escapeAt(screen.getByRole('button', { name: 'In the talk window' }))
    expect(whole()).toBe('page')
    escapeAt(document.body)
    expect(whole()).toBe('page')
  })

  it('gives the window back where it is pressed in the page, with the talk window open beside it', () => {
    render(<Page />)
    enter()
    escapeAt(screen.getByRole('button', { name: 'Full screen' }))
    expect(whole()).toBeUndefined()
  })

  it('gives the window back where nothing has the keyboard once the talk window is minimized', () => {
    render(<Page talk="is-docked is-minimized" />)
    enter()
    escapeAt(document.body)
    expect(whole()).toBeUndefined()
  })

  it('is left to a field with something in it', () => {
    render(<Page />)
    enter()
    const field = screen.getByRole('textbox', { name: 'Search' })
    fireEvent.change(field, { target: { value: 'acme' } })
    escapeAt(field)
    expect(whole()).toBe('page')
    fireEvent.change(field, { target: { value: '' } })
    escapeAt(field)
    expect(whole()).toBeUndefined()
  })

  it.each(['checkbox', 'radio'])('is not left to a %s, which holds a value that no one typed', (type) => {
    render(
      <>
        <Page />
        <input type={type} defaultChecked aria-label="Show done" />
      </>,
    )
    enter()
    escapeAt(screen.getByLabelText('Show done'))
    expect(whole()).toBeUndefined()
  })
})

describe('what steps aside while a part of a page has the whole window', () => {
  it('is the main menu alone: the name of the home node, a notice and the talk window stay', () => {
    const css = readFileSync(join(process.cwd(), 'src/shared/whole/whole.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    const hiding = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].filter(([, selector, rule]) => selector!.includes('[data-whole]') && /display:\s*none|visibility:\s*hidden/.test(rule!))
    expect(hiding.map(([, selector]) => selector!.trim())).toEqual(["[data-whole] [data-slot='sidebar']"])
  })
})
