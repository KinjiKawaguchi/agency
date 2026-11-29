import type { Message, Signed } from '../api/clientApi'
import { newEnvelopeId } from './envelope'
import type { DeviceKey } from './deviceKey'
import { signDocument } from './signing'
import { timestampOf } from './time'

/** A message's id is made as an envelope's is: 16 random bytes as 32 lowercase hex characters. */
export const newMessageId = newEnvelopeId

interface MessageInput {
  org: string
  team: string
  /** The agent's `talkWith`, as the node gave it: never built from a name. */
  to: string
  /** What the owner wrote, already trimmed and checked (`messageTextProblem`). */
  text: string
  /** The reply this message answers: a hint for the agent and the screen, which grants nothing. */
  inReplyTo?: string
  /** The writer's account id. */
  account: string
  id: string
  at: Date
}

/** The message as the protocol's signed body: exactly its fields, and none for an absent reply. */
export const buildMessage = ({ org, team, to, text, inReplyTo, account, id, at }: MessageInput): Message => ({
  id,
  org,
  team,
  to,
  text,
  ...(inReplyTo === undefined ? {} : { inReplyTo }),
  account,
  at: timestampOf(at),
})

/** The message signed by this device, named by `deviceId` as its signer (`agency/v1/message`). */
export const signMessage = (key: DeviceKey, deviceId: string, message: Message): Promise<Signed<Message>> => signDocument(key, 'message', message, deviceId)
