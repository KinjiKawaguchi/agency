/** Only standalone addresses of this client. A link's host, a quoted title and a request id from another team are never inferred. */
export function requestKeysIn(text: string): ReadonlySet<string> {
  const keys = text.matchAll(/(?:^|\s|\]\()\/desk\?item=([\w.:%-]+)(?=$|\s|\))/gu)
  return new Set(Array.from(keys, (match) => new URLSearchParams('item=' + match[1]).get('item')!))
}
