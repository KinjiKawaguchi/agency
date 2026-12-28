import { fireEvent, screen, waitFor, within, type BoundFunctions, type queries } from '@testing-library/react'

// The parts of the inbox's list that are closed until they are asked for: the group of what was handled, and the menus behind the heading's buttons.

/** The group of what was handled as the page has it now, unfolded; nothing while it is not there. */
export function handledNow(name = 'Handled'): HTMLElement | null {
  const group = screen.queryByRole('region', { name })
  const head = group?.querySelector('.inbox-group-head button')
  if (head?.getAttribute('aria-expanded') === 'false') fireEvent.click(head)
  return group
}

/** The group of what was handled once it is there, unfolded. */
export async function handled(name = 'Handled'): Promise<HTMLElement> {
  await waitFor(() => {
    if (handledNow(name) === null) throw new Error(`There is no group named ${name}.`)
  })
  return handledNow(name) as HTMLElement
}

/** Lists what waits for another member too, by the filter. The filter's files have to be loaded (`filterTree.load()`), and a test on a whole page waits for its button here. */
export async function showOthers(): Promise<void> {
  await screen.findByRole('button', { name: /^Filter/ })
  const line = openMenu(/^Filter/).getByRole('checkbox', { name: 'Also show what waits for another member' })
  fireEvent.click(line)
  // The menu closes as a press outside it would close it.
  line.closest<HTMLElement>('[popover]')?.style.removeProperty('display')
}

/** What the button of that name opens. jsdom has no popovers, and hides every one: the one asked for is shown here as a browser would. */
export function openMenu(name: string | RegExp): BoundFunctions<typeof queries> {
  const button = screen.getByRole('button', { name })
  fireEvent.click(button)
  const menu = document.getElementById(button.getAttribute('popovertarget') ?? '')
  if (menu === null) throw new Error(`The button ${String(name)} opens nothing.`)
  menu.style.display = 'block'
  return within(menu)
}
