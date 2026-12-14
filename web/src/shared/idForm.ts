/** The node's rule for an id (`Id::parse`, `docs/protocol.md`): lowercase letters, digits, and hyphens, not starting with a hyphen, at most 40 characters. */
export const isId = (value: string): boolean => /^[a-z0-9][a-z0-9-]{0,39}$/.test(value)
