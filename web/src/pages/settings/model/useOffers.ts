import type { SettingsContext, SettingsRow } from './row'

/**
 * The rows the viewer has, in order. Each row says it with a hook of its own, called here for every row in the same order on every draw: the rows are a constant list, so the
 * hooks are never added or dropped between draws.
 */
export function useOffers(rows: readonly SettingsRow[], context: SettingsContext): readonly SettingsRow[] {
  const offers = rows.map((row) => row.useOffer(context))
  return rows.filter((_row, index) => offers[index] === 'yes')
}
