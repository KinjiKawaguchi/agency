import { screen, waitFor, within } from '@testing-library/react'

/** The open requests of the inbox, found by what a card says: the cards of every group, and none of the decisions made lately, which name the same requests. */
export const pile = {
  queryByText: (text: string): HTMLElement | null => screen.queryAllByRole('option').flatMap((card) => within(card).queryAllByText(text))[0] ?? null,
  findByText: (text: string): Promise<HTMLElement> =>
    waitFor(() => {
      const found = pile.queryByText(text)
      if (found === null) throw new Error(`No card says “${text}”.`)
      return found
    }),
}
