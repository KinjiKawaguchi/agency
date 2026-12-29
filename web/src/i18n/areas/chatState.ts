// The words of the states of a chat, loaded by the files that read them (see ../registry.ts).
import { chatState } from '../en/chatState'
import { chatState as jaChatState } from '../ja/chatState'
import { registerWords } from '../registry'

registerWords('chatState', { en: chatState, ja: jaChatState })
