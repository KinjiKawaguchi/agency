import { at } from '../routes'
import type { OrgTicketsAnswer } from '../ticketsAnswers'
import { checked, type Transport } from './transport'

export interface TicketsCalls {
  /** Every epic of the org with all its children, and every ticket in no epic, as each team's runtime gave them, with the teams that have none and why. The owner's alone (403 for anyone else, 404 for an org that is not theirs). */
  orgTickets: (org: string) => Promise<OrgTicketsAnswer>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const ticketsCalls = ({ get }: Transport): TicketsCalls => ({
  orgTickets: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/tickets', { org }))
    return checked((await import('../ticketsAnswers')).readTickets)(raw)
  },
})
