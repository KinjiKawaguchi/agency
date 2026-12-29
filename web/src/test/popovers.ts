import { fireEvent } from '@testing-library/react'

/** The tests' page has no popover, and hides each one for good: these show and hide one as the browser would, and tell the part of it as the browser does. For a `beforeEach`. */
export function playPopovers(): void {
  const toggle = (box: HTMLElement, newState: 'open' | 'closed') => {
    if ((box.dataset.open === 'open') === (newState === 'open')) return
    box.dataset.open = newState
    box.style.display = newState === 'open' ? 'block' : ''
    fireEvent(box, Object.assign(new Event('toggle'), { newState }))
  }
  HTMLElement.prototype.showPopover = function (this: HTMLElement) {
    toggle(this, 'open')
  }
  HTMLElement.prototype.hidePopover = function (this: HTMLElement) {
    toggle(this, 'closed')
  }
}
