import type { KeptDecision } from '@/entities/outbox'
import type { Choice } from './choice'
import { setSigningNow, signedListeners, signingNow } from './signing'

/** Signs an answer, which is among those being signed until that is over. */
export async function whileSigning(choice: Choice, sign: () => Promise<KeptDecision>): Promise<KeptDecision> {
  setSigningNow([...signingNow(), choice])
  try {
    const kept = await sign()
    for (const tell of signedListeners) tell(choice.item, kept)
    return kept
  } finally {
    setSigningNow(signingNow().filter((one) => one !== choice))
  }
}
