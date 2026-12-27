const STORAGE_KEY = 'agency.noticesWhenClosed'

/** Whether turning the notices of this browser on turns on those of the time it is closed too: yes, until the viewer turned those off by themselves. */
export function wantsWhenClosed(): boolean {
  try {
    return window.localStorage.getItem(STORAGE_KEY) !== 'off'
  } catch {
    return true
  }
}

export function setWantsWhenClosed(isWanted: boolean): void {
  try {
    if (isWanted) window.localStorage.removeItem(STORAGE_KEY)
    else window.localStorage.setItem(STORAGE_KEY, 'off')
  } catch {
    // Storage can be blocked: the next time the notices are turned on, both ways are.
  }
}
