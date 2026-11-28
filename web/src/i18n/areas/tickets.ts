// The words of the tickets area, loaded by the files that read them (see ../registry.ts).
import { tickets } from '../en/tickets'
import { tickets as jaTickets } from '../ja/tickets'
import { registerWords } from '../registry'

registerWords('tickets', { en: tickets, ja: jaTickets })
