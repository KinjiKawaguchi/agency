/** The browser this page is open in, where what is said depends on it. One that does not say its name is not guessed at. */
export type BrowserHere = 'chrome' | 'edge' | 'safari' | 'other'

/** What Chromium browsers say of themselves (`navigator.userAgentData`), which TypeScript's own types do not have. */
interface Named {
  vendor: string
  userAgentData?: { brands: readonly { brand: string }[]; mobile: boolean }
}

export function browserHere(self: Named = navigator): BrowserHere {
  const said = self.userAgentData
  if (said === undefined) return self.vendor.startsWith('Apple') ? 'safari' : 'other'
  // Their windows on a phone are other ones than the words and pictures here are of.
  if (said.mobile) return 'other'
  const has = (name: string): boolean => said.brands.some(({ brand }) => brand === name)
  return has('Google Chrome') ? 'chrome' : has('Microsoft Edge') ? 'edge' : 'other'
}
