# Talking to a team's agents

This guide is for the owner of a team. It says what writing to an agent from the Agency app is, which device can do it, what you see after you send, and how to turn it on for a team and off again.

The Japanese version is [talk.ja.md](talk.ja.md). It has the same sections; this English version is the source.

The examples use the account `alice`, the org `acme`, and the team `app`; use your own. The words follow the [glossary](glossary.md#conversations-with-agents): a **message** is what you write, a **reply** is what the agent writes back, and the two together are a **conversation**.

## What it is

You write to one agent of a team you own, in the app, and its reply comes back to the same place. Agency carries the words both ways and does nothing else with them: it sends them to no other agent, sums nothing up, and no agent has a role of its own for this. Any agent of any of your teams is talked to the same way.

- A message is not a decision. It answers no request, approves nothing and sets nothing. To decide, answer the request.
- A message is signed by one of your devices, so the team's node can tell it is yours, and it is a signed kind of its own that no decision's signature can pass for.
- Text goes in and out. In the iPhone and Mac apps, and in the desktop app on Windows, you can also speak a message into the field (see [Speaking a message](#speaking-a-message)); what you speak becomes text, and the text is a message like any other.

## Who can write, and from which device

Only the **owner of the team** (the member whose answer an unaddressed request waits for) writes to its agents: the member who owns the team on the node that runs it. Nobody else sees an agent to talk to, and a member the node hosts (a guest) never does.

The words you write become instructions to an agent that runs as a program on the team's machine, so the team takes a message only from a device whose key is kept where such a program cannot read it. By default that is `hardware`:

| Where the key is kept | Which device | Writes by default |
|---|---|---|
| `hardware` | The iPhone app and the Mac app (the Secure Enclave keeps the key and never gives it out) | Yes |
| `browser` | A browser (a key the browser cannot export, in a profile the machine's operating-system account can read) | No |
| `file` | The CLI at the node's terminal | Never |

- **A browser shows a warning before you type.** The page that opens a conversation says, above the field, that the team does not take this device's key, or may not. The ⓘ beside it says what the team takes (for example "This team takes messages only from a key kept in hardware") and where this device's key is kept. You can still write; a message the team does not take is shown as **Not delivered** with the reason, and never disappears silently.
- **A device added before custody existed counts as `file`.** Add the phone again (**Settings**, then **Browsers and apps that sign**), so that it says it keeps its key in hardware. The addition is always held for the org's root key. It then waits for `agency root-sign`, run on the node whose org root key is in the keychain (it asks for your presence there; anywhere else it shows "Waits, not signed here"). Compare the pairing code on the phone with the one it prints before you approve.
- **Read where the device says it keeps its key before you approve it.** A device request is the device's own word about its key: nothing but you checks what it says. When the device that approves keeps its own key less well than the claim, the node holds the addition for `agency root-sign`; a phone or a Mac that approves a `hardware` claim is not held, so read the claim in **Browsers and apps that sign** before you approve. The request shows that claim (`hardware`, `browser` or `file`) beside its pairing code wherever you approve it: in **Settings** of the browser, or on the app's own screen of its devices, and in `agency root-sign` when the addition is held (a request that states no custody counts as `file`, and `agency root-sign` then prints only its pairing code). Approve `hardware` only for an iPhone or a Mac that you are holding and whose pairing code you compared with the one on its screen. Be wary of a `hardware` request that arrived directly on the node's own machine with no sign-in: a program there can make one. A request that says it is the CLI, or any other key kept in a file, but claims `hardware`, is not approved. At `agency root-sign`, answer `n`, which leaves it held for the next run, then drop it with `agency root-sign --refuse <id>` (the id its line shows) and run `agency root-sign` again for anything else that waited with it. A key claimed as `hardware` is the one a team takes messages from by default, so a false claim would let a program send messages to your agents.
- **To let browsers write too**, add `browser` to the team's `talk.custody` (see below). Do that only on a machine where the agents do not run under the same operating-system account as your browser; otherwise the agents can read the same profile. `file` is never accepted. In an org written in units, the org's definition says it for the team, signed by the root key (`units[].team.talk`): the node and the harness read that one setting, with no restart. The node never reads a `talk.custody` in `config.json` (`agency status` names one that is there). Letting browsers write waits for `agency root-sign` on the node whose org root key is in the keychain.

## Writing a message

Open **Talk** in the menu for the agents you can talk to, or press the speech-bubble icon, named **Talk to**, on an agent's row on the org screen or on the agent's page. A team's agent is listed only when its team's node takes messages. In the iPhone and Mac apps the list is the page **チャット** on the **組織** tab, and **話しかける** is the speech-bubble icon on an agent's row of the org screen.

- The field takes up to 4,000 characters. **Cmd or Ctrl and Enter sends**; Enter alone starts a new line, and an Enter that confirms a Japanese conversion never sends. The words you have not sent are kept on the device for that conversation. In the apps, Return starts a new line, and Command-Return or the button sends. In the desktop app, Ctrl and Enter sends, and while a message waits to be sent again (the node was busy or did not answer) the field is held as it was and only **Send again** sends it; **Write again** gives the field back.
- A message with a character that hides or reorders text, or a control character other than a line feed and a tab, is refused before anything is signed, with the reason.
- Each message asks for your presence once, when you send it: Face ID on an iPhone, Touch ID or the Mac's password on a Mac, and the sheet names the agent. A message that is sent again, by itself or with **Send again**, is the same signed message and asks for nothing.
- In the apps, a conversation whose team's node takes no message from this device's key, or a device that has no key, says so in place of the field, before you type, not as **Not delivered** after.
- A message is good for **one hour**. If the agent's session has not taken it by then, it expires and is never delivered late. Send a new one if you still mean it.

## Speaking a message

In the iPhone and Mac apps the field has a **声で入力** (Speak) button and a choice of language, Japanese or English, which the device keeps. This is the whole feature: speech becomes text in the field, and nothing else.

- **Nothing is sent by your voice.** What you say goes into the field, after what you have already written, for you to read and edit; it is part of the draft, which the app keeps on the device for that conversation as it keeps typed words. Only a phrase the recognizer has finished goes in: words still being said are shown apart and are let go if you stop, leave or send before they are finished. You send it as you send typed words, with the button or Command-Return, and it asks for the same Face ID or Touch ID. There is no "send when I stop talking" and no spoken command; the words are not read as commands anywhere. Pressing send while the app is listening stops it first, so what is signed is what is in the field, not the words still being said.
- **The first press asks.** The app asks for the microphone and for speech recognition when you first press the button, not when it starts. If you refuse, the button says what to change in the Settings, and typing is as it was.
- **Where the audio goes.** A language the device can recognize on the device is recognized there, and the audio does not leave it. For a language it cannot, the app tells you that Apple's servers would do it and asks before the first use; you can say no, and nothing is heard. Agency keeps no recording and sends no audio, and puts no audio or words in a log or a report.
- **It stops when you leave.** The app listens only while the button is on, and stops when you press it again, when you send, when you leave the page, and when the app goes to the background or the screen is locked or you switch to another app. Nothing is sent after the screen is unlocked.
- A microphone or speech recognition you refused stays refused until you change it in the Settings; typing is always there.

### In the desktop app

On Windows the box has a **Voice input** button, which works as in the iPhone and Mac apps: only words the recognizer finished go into the field, at the cursor, as part of the draft; what it still guesses at is shown under the field and let go when it stops; only **Send** or Ctrl and Enter sends, and sending stops the listening first. You speak in the app's language. While a message waits to be sent again the field is held, and the button with it.

- **Where the audio goes.** The recognizer is Windows' own speech recognition, whose dictation is done by Microsoft's online speech recognition: the audio leaves the machine for Microsoft. The first press in each run of the app says so and listens only after you press **Agree**; **Not now** hears nothing. Windows also asks that **Online speech recognition** is on in its Settings (Privacy & security, Speech), and the box says so when it is off. Agency never receives the audio and keeps no recording.
- **It stops when you leave.** It listens until you press **Stop**, send, go back to the list, go to another page, or another window takes the focus, or until Windows ends it after a long pause.
- A microphone that Windows does not let the app use, no microphone, no network, or a language whose speech Windows does not have is said under the field, with the setting to change; typing is as it was.

Linux has no speech recognizer of the system's, and the app sends no audio to a service you did not choose, so on Linux the box has no voice button and works as before. A recognizer that runs on the machine could be added later, as its own change.

## What you see

After you press send, the message is in the conversation at once, at the end, marked **Sending…**, and the field is empty. It is kept on your device until your node has taken it. When the node's own copy of the message is read, it takes the place of the one shown, without a jump, and the mark goes away; then the node says where it is. A message that cannot go stays where it is, with the reason. In the desktop app the words stay in the field, held, while the key is asked and the node answers, and move to the conversation, marked **Sending…**, when the node has taken the message. In a browser, a message that the agent does not have yet is paler, and the ⓘ beside it says **Sending…** or who it waits for.

| What the screen says | What it means |
|---|---|
| Sending… | On its way to your node, or taken by it and waiting for its copy to be read in the conversation. |
| Not sent yet. Next try … | Your node did not answer; the same signed message is sent again by itself, and **Send again** sends it at once. |
| Not sent: <reason> | Your node refused it for good. **Discard** puts the words back in the field. |
| Waiting for <agent> | The team's node holds it and the agent's session does not have it yet. |
| Delivered to <agent> | The agent's session has it. This does not say the agent has read it or will do what it says. |
| Not delivered. It expired before the agent took it. | It did not reach the session within an hour. |
| Not delivered. <why> | The team's node refused it. The line, or in a browser the ⓘ at its end, says why in one sentence, never in the node's own words: for example that this device's key is not kept where this team takes it, or that the agent is not taking messages now. |
| No reply yet | A delivered message has waited a day for a reply. It is a fact, not a failure. |

When an agent's session is not running, its conversation says so; a message waits for it until it starts, for an hour at most.

## The reply and its notice

The reply is the agent's last message of the turn that your message started. It is shown as plain text or simple Markdown, never as anything that runs, and a link shows its address beside its words. It is signed by nobody and grants nothing: a reply is not a decision.

A reply that looks as if it holds a secret (a key or a token) is **held**: the conversation says so and shows no text. The agent is told that you did not see it, and writes its answer again without the secret: the held reply stays in the conversation, closed, and the new reply follows it, marked as written again after a held reply. Read it with that in mind: a secret split up or encoded can pass the check that held the first one. A held reply is not the answer, so the conversation still waits for one. After 3 held replies to one message, the agent cannot answer it again.

A reply sends a notice like the app's other notices: **AI agent “<label>” replied**, in the page while it is open and by push when the app is closed, set up as in [Notifications with the app closed](install.md#notifications-with-the-app-closed-check-and-turn-off). The push has no text from the reply and, on a node that hides titles, says only **An AI agent replied**. Opening it opens the conversation, which reads the reply from your node.

What the agent may do with a message is bounded in the words it is given: it treats it as it would your words typed at its own terminal, except that it decides nothing, changes none of its own permissions, rules or configuration, does nothing irreversible or outside the org without asking back first, passes it on to others only as its own words, and holds no secret in its reply, since the reply leaves the machine.

## What is kept

Your node keeps the conversation (the messages' and replies' text) for the last 500 entries of each conversation and at most 30 days, and never writes it to a log. [data.md](data.md) says where and how to delete it. The team's harness keeps a message until its session has it, under its own state directory.

## Turn it on for a team

You need: a node and a harness that both list the `agentMessages` capability, the org's root key, and a device that keeps its key in hardware. For the phone to say so, every node of the org lists the `deviceCustody` capability too (the root writes a device's custody only then); a phone added without it counts as `file`. Turn it on for one team first, one whose agents' work is easy to review.

1. **The node.** With nothing set in the org's definition, the team takes messages from `hardware` devices only. The node reads who may write from the definition alone, never from `config.json`: to let browsers write too, change the team's setting in the owner's app, or run this at the node that keeps the org's root key. Either way the change is held for `agency root-sign`, which signs it only where the root key asks for presence (a passphrase, or the platform's check):

   ```sh
   agency talk-custody --org acme --team app --custody hardware,browser
   agency root-sign --org acme
   ```

   `--custody hardware` takes browsers out again, signed at once. The setting has its place in an org written in units: an org written with departments and teams moves with `agency org-shape` first.
2. **The harness.** In the team's harness configuration, add the section that pins who may write. Each value is exactly what the node has for this team; a mistake in any of them leaves messages off, and never turns them on by accident:

   ```json
   "runtime": { "talk": { "enabled": true, "rootKey": "<the org's root public key>", "owner": "alice", "org": "acme", "team": "app", "custody": ["hardware"] } }
   ```

   Then follow the harness's own rollout steps (they are in the epic's comments, [#808](https://github.com/KinjiKawaguchi/agency/issues/808)): install its hooks again and restart the team's sessions as they say.
3. **The phone.** Make sure the iPhone is a device of the org with its key in hardware (above).
4. **Check.** `agency talk-check --org acme --team app` reads, and changes nothing. It prints each check as passed, failed (with what to do) or not checkable on this machine: the team's `talk.custody` is the org's setting, or the default when it sets none; the root key is in the keychain and is not the account key; you have a `hardware` device; the harness's `talk` section is on and names this node's root key, owner, org and team; the harness's state directory and its socket are private to this operating-system account; and both sides list `agentMessages`.
5. **Try it.** Write one message from the phone to an agent. It should be delivered, the agent's session should have it, and its reply should come back with a notice. Then write one from a browser: it should show **Not delivered** with the reason, not silence.

## Turn it off again

- **At the harness (the quick way).** Set `runtime.talk.enabled` to `false`, or remove the section. At the next call the harness no longer offers messages, the team's agents drop out of **Talk**, and nothing more is delivered: neither your messages nor the messages other teams' agents write to its agents. This is the only way to stop the agents' messages. A message already stored stays on that machine; delete its `talk/` directory under the team's state directory if the messages and replies must not stay.
- **Not at the node.** The node reads who may write to a team's agents from the org's definition alone, so no setting of `config.json` stops messages: use the harness's switch above, or take browsers out of the team's setting in the owner's app.

Try the harness's switch once before the first real message.
