# Talk state

This unpublished crate holds what the app keeps of the agents its account may talk to and of the conversations it has read. It has no GPUI, credentials, signing or network scheduling. The home node works out what is last, what is unread and where a message is; this crate decides only what the app does with those answers.

## Access

`Talk` is the state for the selected account. `begin_refresh` gives a handle that only the current attempt can complete, and only once; `finish_refresh` takes what `ReadClient::conversations` returned. `access()` says one of four things: loading (not known, which is not "no"), none (the node lists no `agentMessages`, or answered 404: nothing is shown, not even that talk exists), unknown (the first read failed, told by its kind), or the list that was read. A refresh or a later failure keeps the list that was read, with the status saying so. A guest is never asked: the shell starts no read for one. Call `switch_account` on every account or admission change.

`with_unread` puts the count a read mark answered into one agent's row, unless a list has been read since the mark was sent (`list_version`): that list's own count is newer. The app never counts replies itself, and a count the node did not give stays missing.

## The list

`filter_agents` narrows by words (every word in a name or a team's name, any case) and by chosen teams; `team_choices` offers the teams the list has, a shared label told apart by its org. A search or a chosen team narrows the rows but not the teams to choose from. `total_unread` is a total only when the node gave a count for every agent and every team was read: a partial sum is a lower bound and is never drawn as the total. Words are folded by Unicode lower case; the web also folds width (NFKC), which this crate does not yet.

## The read mark

`ReadMarks` decides when the account's read mark of a conversation moves: to its newest entry, once that entry has been on the screen, and once for each newest entry. A refusal (403) stops every conversation for good, an entry the node does not hold (404) is let go, and any other failure leaves the entry as sent: it is tried again only for a newer entry, or when the conversation is opened again (`reopened`), never at the next start. Keep one for each account.

## The custody note

`custody_note` says before anything is typed whether the team's node takes a message from a key kept here: nothing, that the team takes none, or the custodies it takes.
