/** Whether a chunk of `gzip` bytes is over the `limit` it is held to. */
export function isOverLimit(gzip: number, limit: number): boolean {
  return gzip > limit
}
