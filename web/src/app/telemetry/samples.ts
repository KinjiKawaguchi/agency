// How long the page's own calls to its home node took, kept until the next report; only the newest are kept.

import type { Sample } from '../../api/samples'

/** What the node takes in one report. */
export const MAX_SAMPLES_PER_REPORT = 200

/** The samples waiting for the next report: the newest `MAX_SAMPLES_PER_REPORT`, oldest first; the older ones are dropped, never sent in a second request. */
export interface SampleQueue {
  add: (sample: Sample) => void
  /** Takes everything that waits, oldest first, and leaves nothing. */
  take: () => Sample[]
  /** Puts samples that were taken but not taken in back in front of the newer ones, within the same limit: the newest are kept. */
  putBack: (samples: readonly Sample[]) => void
  size: () => number
  clear: () => void
}

export function createSampleQueue(limit = MAX_SAMPLES_PER_REPORT): SampleQueue {
  let waiting: readonly Sample[] = []
  return {
    add: (sample) => {
      waiting = [...waiting, sample].slice(-limit)
    },
    take: () => {
      const taken = [...waiting]
      waiting = []
      return taken
    },
    putBack: (samples) => {
      waiting = [...samples, ...waiting].slice(-limit)
    },
    size: () => waiting.length,
    clear: () => {
      waiting = []
    },
  }
}
