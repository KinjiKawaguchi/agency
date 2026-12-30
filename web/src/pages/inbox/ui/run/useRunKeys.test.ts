// @vitest-environment jsdom
import { isSomethingOver } from './useRunKeys'

afterEach(() => document.body.replaceChildren())

const draw = (html: string): HTMLElement | null => {
  document.body.innerHTML = html
  return document.querySelector<HTMLElement>('.run')
}

describe('what has the keys of the screen', () => {
  it.each([
    ['a confirmation', '<section class="run" role="dialog"></section><div role="alertdialog"></div>'],
    ['another dialog', '<section class="run" role="dialog"></section><div role="dialog"></div>'],
    ['a dialog inside it', '<section class="run" role="dialog"><div role="dialog"></div></section>'],
  ])('is %s that lies over it', (_what, html) => {
    expect(isSomethingOver(draw(html))).toBe(true)
  })

  it.each([
    ['itself', '<section class="run" role="dialog"></section>'],
    ['a window behind it', '<section class="run" role="dialog"></section><div inert><div role="dialog"></div></div>'],
    ['a menu that is closed', '<section class="run" role="dialog"><div role="dialog" popover></div></section>'],
  ])('is not %s', (_what, html) => {
    expect(isSomethingOver(draw(html))).toBe(false)
  })
})
