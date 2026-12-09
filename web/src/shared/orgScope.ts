/**
 * The orgs a screen shows out of those it can read: the one the address names while it is not chosen away, else the orgs chosen for every screen that the screen can read,
 * else every org it can read (nothing chosen, or none of the chosen ones readable here).
 */
export function scopedOrgs(readable: readonly string[], chosen: readonly string[], pinned?: string): readonly string[] {
  if (pinned !== undefined && readable.includes(pinned)) return [pinned]
  const kept = readable.filter((id) => chosen.includes(id))
  return kept.length === 0 ? readable : kept
}
