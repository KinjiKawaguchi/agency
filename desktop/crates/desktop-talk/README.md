# Talk state

This unpublished crate holds what the app keeps of the agents its account may talk to and of the conversations it has read. It has no GPUI, credentials, signing or network scheduling. The home node works out what is last, what is unread and where a message is; this crate decides only what the app does with those answers.

## Access

`Talk` is the state for the selected account. `begin_refresh` gives a handle that only the current attempt can complete, and only once; `finish_refresh` takes what `ReadClient::conversations` returned. `access()` says one of four things: loading (not known, which is not "no"), none (the node lists no `agentMessages`, or answered 404: nothing is shown, not even that talk exists), unknown (the first read failed, told by its kind), or the list that was read. A refresh or a later failure keeps the list that was read, with the status saying so. A guest is never asked: the shell starts no read for one. Call `switch_account` on every account or admission change.

`with_unread` puts the count a read mark answered into one agent's row, unless a list has been read since the mark was sent (`list_version`): that list's own count is newer. The app never counts replies itself, and a count the node did not give stays missing.

## The list

`filter_agents` narrows by words (every word in a name or a team's name, any case) and by chosen teams; `team_choices` offers the teams the list has, a shared label told apart by its org. A search or a chosen team narrows the rows but not the teams to choose from. `total_unread` is a total only when the node gave a count for every agent and every team was read: a partial sum is a lower bound and is never drawn as the total. Words are folded by Unicode lower case; the web also folds width (NFKC), which this crate does not yet.

## The read mark

`ReadMarks` decides when the account's read mark of a conversation moves: to its newest entry, once that entry has been on the screen, and once for each newest entry. A refusal (403) stops every conversation for good, an entry the node does not hold (404) is let go, and any other failure leaves the entry as sent: it is tried again only for a newer entry, or when the conversation is opened again (`reopened`), never at the next start. Keep one for each account.

## The mark's answer

`mark_outcome` reads the node's answer to a read mark: a 403 is a refusal (the marks end), a 404 lets the entry go, and everything else is a failure that changes nothing here, a 401 included. A sign-in that is gone is the page's to mend, not this state's.

## Writing

`Draft::check` is the text of a message: `agency-proto`'s own rule (`is_conversation_text`, 1 to 4,000 characters, no control character but a line feed and a tab, none that hides or reorders a line) decides, and the error only says which way a refused text failed, for the words the person reads. Nothing is cleaned up: what is sent is what was written. `Composer` keeps what was written and not sent for each conversation, for one account.

`Sending` is one send, from the press to the node's answer, and nothing in it signs, posts or reads a clock: each step says what the caller does next (`Effect`), and the caller says what came of it. The provider is asked once, by the `Ask` that `begin` gives, with an id and a time made for this send; a signed message is kept as the bytes that were signed. A busy node (503) or no answer (or a server error) is posted again as the very same message (same id, same bytes, no new ask) while it is not over an hour old, since the node answers a copy where it is and hands it over once and a copy signed again under the old id is a conflict. The age is asked at the signature too: one that comes back past the hour is of a message no node takes, so nothing is posted. A refusal, a device the node does not take (`DeviceNotAccepted`, which a new sign-in does not mend), an expiry or a declined signature ends the send: the person writes again, which is a new send with a new id, a new time and a new ask, and the words go back to the composer. A message the node took (`Taken`) is queued or delivered, never "read by the agent": a team may still refuse it later, and that shows in the conversation as the message's state.

## Replies to tell

`ReplyReadings` keeps the ids of the replies read in each conversation, as the web's notices do (`web/src/features/notices`): the first read of a conversation is what later reads are told against and tells nothing, and a reply that was not in the last read is a `NewReply`, once. `conversations_to_read` names what to read for that: the conversations the list says await a reply, those that stopped awaiting since the last list (`conversations_ended`, since the node stops saying so once the reply is kept, which can be before the app read it), and the one on the screen, each once. `reply_notice` is what the notification says: none for a reply in the conversation on the screen, the agent's name and its conversation for one agent (two replies of one agent are one agent), a count and the talk list for several, the app's name as its title, and never what the agent wrote. When the node keeps labels off notifications (`hidesTitles`), it names no agent.

## The custody note

`custody_note` says before anything is typed whether the team's node takes a message from a key kept here: nothing, that the team takes none, or the custodies it takes.
