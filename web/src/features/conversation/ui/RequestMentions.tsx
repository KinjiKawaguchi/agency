import { RequestLine, useOpenRequests } from '@/entities/request-link'
import { requestKeysIn } from '../model/requestMentions'

/** A link is drawn separately from untrusted text. Its title, state and destination come from an accessible request. */
export function RequestMentions({ text }: { text: string }) {
  const keys = requestKeysIn(text)
  return keys.size === 0 ? null : <Resolved keys={keys} />
}

function Resolved({ keys }: { keys: ReadonlySet<string> }) {
  const items = useOpenRequests()
  return items.filter((item) => keys.has(item.key)).map((item) => <RequestLine key={item.key} item={item} />)
}
