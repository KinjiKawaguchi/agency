import { fireEvent, screen, within, type BoundFunctions, type queries } from '@testing-library/react'

/** What the button of that name opens. jsdom has no popovers, and hides every one: the one asked for is shown here as a browser would. */
export function openMenu(name: string | RegExp): BoundFunctions<typeof queries> {
  const button = screen.getByRole('button', { name })
  fireEvent.click(button)
  const menu = document.getElementById(button.getAttribute('popovertarget') ?? '')
  if (menu === null) throw new Error(`The button ${String(name)} opens nothing.`)
  menu.style.display = 'block'
  return within(menu)
}
