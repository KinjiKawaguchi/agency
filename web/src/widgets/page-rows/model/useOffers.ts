import type { Offer, PageRow, RowContext } from './row'

/**
 * Whether the viewer has each of the rows, in their order. Each row says it with a hook of its own, called here for every row in the same order on every draw: the rows are a constant list, so the
 * hooks are never added or dropped between draws.
 */
export const useOfferOfEach = <Context extends RowContext>(rows: ReadonlyArray<PageRow<Context>>, context: RowContext): readonly Offer[] => rows.map((row) => row.useOffer(context))

/** The rows the viewer has, in order. */
export function useOffers<Context extends RowContext>(rows: ReadonlyArray<PageRow<Context>>, context: RowContext): ReadonlyArray<PageRow<Context>> {
  const offers = useOfferOfEach(rows, context)
  return rows.filter((_row, index) => offers[index] === 'yes')
}
