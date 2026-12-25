import vectors from '../../../testdata/vectors.json' with { type: 'json' }

const vector = vectors.heldApproval
const newest = JSON.parse(vector.newest.canonical) as { org: string; version: number; root: { account: string; publicKey: string } }

/** What the root's node answers for the held change of `testdata/vectors.json` (`heldApproval`): its newest version, and the change as `rootChanges` gives it. */
export const VECTOR_TERMS = {
  org: newest.org,
  root: newest.root.publicKey,
  account: newest.root.account,
  after: newest.version,
  afterDigest: vector.newest.digest,
  custody: 'browser',
  change: vector.held,
} as const
