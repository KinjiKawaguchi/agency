import type { KeptDecision } from '@/entities/outbox'
import type { Choice } from './choice'
import { setSigningNow, signedListeners, signingNow } from './signing'

/** Signs an answer of this account, which is among those being signed until that is over. */
export async function whileSigning(account: string, choice: Choice, sign: () => Promise<KeptDecision>): Promise<KeptDecision> {
  const signing = { account, choice }
  setSigningNow([...signingNow(), signing])
  try {
    const kept = await sign()
    for (const tell of signedListeners) tell(choice.item, kept)
    return kept
  } finally {
    setSigningNow(signingNow().filter((one) => one !== signing))
  }
}
