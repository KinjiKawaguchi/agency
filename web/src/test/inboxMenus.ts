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

/** The waiting row of a stopped answer, with its reason and controls in view. */
export async function openFailedAnswer(title: string): Promise<HTMLElement> {
  const label = await screen.findByText(title, { selector: '.failed-answer-rows summary .inbox-title' })
  const row = label.closest('details') as HTMLDetailsElement
  if (!row.open) fireEvent.click(row.querySelector('summary') as HTMLElement)
  return row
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

/** The button of that place in the head of the open request; of the one with that title, when it is still on its way. */
async function headButton(selector: string, title: string | undefined): Promise<HTMLButtonElement> {
  return waitFor(() => {
    const item = [...document.querySelectorAll('.inbox-item.is-request')].find((one) => title === undefined || one.querySelector('h2')?.textContent === title)
    const found = item?.querySelector<HTMLButtonElement>(selector)
    if (found === null || found === undefined) throw new Error(`The open request has no button at ${selector}.`)
    return found
  })
}

/** Presses a button as a pointer does: what closes at a press outside it hears the press before the click. */
function press(button: HTMLElement): void {
  fireEvent.pointerDown(button)
  fireEvent.pointerUp(button)
  fireEvent.click(button)
}

/** The menu to decide of the open request, opened from its head, with the box in it. */
export async function openDecide(title?: string): Promise<BoundFunctions<typeof queries>> {
  const button = await headButton('.inbox-decide > button', title)
  if (button.getAttribute('aria-expanded') === 'false') press(button)
  return waitFor(() => {
    const box = document.querySelector<HTMLElement>('.inbox-decide-menu .inbox-box')
    if (box === null) throw new Error('The menu to decide has no box yet.')
    return within(box)
  })
}

/** The comments of the open request, opened from its head. */
export async function openComments(title?: string): Promise<BoundFunctions<typeof queries>> {
  const button = await headButton('.request-comments > button', title)
  if (button.getAttribute('aria-pressed') === 'false') press(button)
  return waitFor(() => {
    const drawer = document.querySelector<HTMLElement>('.page-drawer')
    if (drawer === null) throw new Error('The comments are not drawn yet.')
    return within(drawer)
  })
}
