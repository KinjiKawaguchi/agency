# Desktop inbox words

This unpublished crate holds the desktop app's English and Japanese inbox words. It has no GPUI, model, protocol or external dependency, so the generic components never carry app wording.

`signin.rs` holds the sign-in screen's sentences, which the desktop app needs because it signs in through the system browser (agreed with the web's owner; the glossary's terms are checked by a test). Three sentences of it are the web's own and are generated into `labels.rs` (`app.unreachable`, `app.writeBusy`, and `app.writeNotAccepted`, which the screen puts after its own sentence as the web puts a failed write's two together).

`composer.rs` holds what the composer says that the web has no counterpart for: no key to sign messages with, a message not signed, a busy node (and the wait it asked for), no answer from the node, a message over an hour old, the button that sends again, and the custody a team takes when this app's key is in hardware. The rest of the composer is the web's own, generated into `talk.rs` (`composer_*`, `custody_*`): the field, its hint, the send button with its key, the count and its limit, the hidden-character line, `Not sent.`, `Signing…`, the setting that turns messages off, the line for a device that is not added in an org, and `Write again`. Nothing here promises that a secret in a message is caught (a test refuses the words).

`voice.rs` holds voice input's words in the composer. The button's name is the web's (`icons.mic`, the glossary's **Voice input**); the rest names Windows' settings and Microsoft's online recognition, which the web's words (a browser's) cannot say, so they are the app's own. Each problem says that typing goes on, which a test checks.

`startup.rs` holds the native app's discovery and update notices, which have no web counterpart because the web ships with its node. Its Japanese update notices are checked against the Apple app's `JaCompatibility`; before admission is known, the node update notice addresses the node's owner rather than assuming the viewer owns it. These notices are reviewed directly instead of being generated from inbox words.

The words are the web's: `labels.rs` and `templates.rs` are generated from `web/src/i18n/{en,ja}/inbox.ts`, `shell.ts` and `rootChanges.ts` (the root key's held changes, which the inbox lists as signature rows) by `tools/inbox-words.mjs`, and `talk.rs` from `talk.ts`, `talkRefusal.ts` and `notices.ts` (the list of agents, the reading of a conversation and the notification of a reply, whose label is said for one agent and a count for several; a sentence that names the browser says the app instead, as the web's own sentence with that one part swapped), which evaluates each web function and writes a Rust method with typed arguments. Nothing interprets a template at run time. A value is inserted as plain text exactly where the web puts it; braces in the wording stay literal.

The generator refuses wording it cannot reproduce: a template that drops a value, a template or count that branches on a value other than a count's singular, a missing entry, a control character or a lone surrogate. A count keeps the web's singular wording for one and its plural wording for every other number, zero included.

## Changing the words

Change the web's wording first (the glossary decides the terms), then run from `desktop/`:

```sh
node tools/inbox-words.mjs --write
```

CI's `desktop-words` job (`.github/workflows/desktop-words.yml`, run for a change to the desktop or to the web's words it reads) runs `node tools/inbox-words.mjs` without `--write`, which fails when the generated files differ from the web. It also runs the guard's refusal tests (`tools/inbox-words.test.mjs`), breaks each deciding line of the guard in turn (`tools/wording-mutants.mjs`) and requires the named test to fail. `ci/mutants.py` changes the generated Japanese failure title, the English singular and value insertion and requires the crate's Rust tests to fail.
