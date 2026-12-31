/**
 * The tests' page has no popover, and hides each one for good: these show and hide one as the browser would, and tell the part of it as the browser does. For a `beforeEach`.
 * The event is sent as it is and not through the testing library's `act`: a part may open a popover from an effect, and React cannot start a second round of work inside its first.
 */
export function playPopovers(): void {
  const toggle = (box: HTMLElement, newState: 'open' | 'closed') => {
    if ((box.dataset.open === 'open') === (newState === 'open')) return
    box.dataset.open = newState
    box.style.display = newState === 'open' ? 'block' : ''
    box.dispatchEvent(Object.assign(new Event('toggle'), { newState }))
  }
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    toggle(this, 'open')
  }
  HTMLElement.prototype.hidePopover = function (this: HTMLElement) {
    toggle(this, 'closed')
  }
}
