// Whose reply a request waits for, loaded by the files that read it (see ../registry.ts).
import { waitingRequest } from '../en/waitingRequest'
import { waitingRequest as jaWaitingRequest } from '../ja/waitingRequest'
import { registerWords } from '../registry'

registerWords('waitingRequest', { en: waitingRequest, ja: jaWaitingRequest })
