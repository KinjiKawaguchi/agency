// What a conversation is keyed by (`talkWith`, the target a message names) is one URL path segment that no parser resolves: it starts with a letter or a digit and
// holds letters, digits, `_` and `-`, at most 120 characters (docs/protocol.md, "Conversations with agents"). A client checks it where it reads an answer and
// before it builds a route from one, so that a `.` or `..` (or anything else a path would resolve) never reaches a request.
const TALK_TARGET = /^[A-Za-z0-9][A-Za-z0-9_-]{0,119}$/

export const isTalkTarget = (value: unknown): value is string => typeof value === 'string' && TALK_TARGET.test(value)
