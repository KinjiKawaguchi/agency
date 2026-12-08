# Desktop inbox words

This unpublished crate holds the desktop app's English and Japanese inbox words. It has no GPUI, model, protocol or external dependency, so the generic components never carry app wording.

`signin.rs` holds the sign-in screen's sentences, which the desktop app needs because it signs in through the system browser (agreed with the web's owner; the glossary's terms are checked by a test). Three sentences of it are the web's own and are generated into `labels.rs` (`app.unreachable`, `app.writeBusy`, and `app.writeNotAccepted`, which the screen puts after its own sentence as the web puts a failed write's two together).

`startup.rs` holds the native app's discovery and update notices, which have no web counterpart because the web ships with its node. Its Japanese update notices are checked against the Apple app's `JaCompatibility`; before admission is known, the node update notice addresses the node's owner rather than assuming the viewer owns it. These notices are reviewed directly instead of being generated from inbox words.

The words are the web's: `labels.rs` and `templates.rs` are generated from `web/src/i18n/{en,ja}/inbox.ts`, `shell.ts` and `rootChanges.ts` (the root key's held changes, which the inbox lists as signature rows) by `tools/inbox-words.mjs`, and `talk.rs` from `talk.ts` and `talkRefusal.ts` (the list of agents and the reading of a conversation; a sentence that names the browser says the app instead, as the web's own sentence with that one part swapped), which evaluates each web function and writes a Rust method with typed arguments. Nothing interprets a template at run time. A value is inserted as plain text exactly where the web puts it; braces in the wording stay literal.

The generator refuses wording it cannot reproduce: a template that drops a value, a template or count that branches on a value other than a count's singular, a missing entry, a control character or a lone surrogate. A count keeps the web's singular wording for one and its plural wording for every other number, zero included.

## Changing the words

Change the web's wording first (the glossary decides the terms), then run from `desktop/`:

```sh
node tools/inbox-words.mjs --write
```

CI's `desktop-words` job (`.github/workflows/desktop-words.yml`, run for a change to the desktop or to the web's words it reads) runs `node tools/inbox-words.mjs` without `--write`, which fails when the generated files differ from the web. It also runs the guard's refusal tests (`tools/inbox-words.test.mjs`), breaks each deciding line of the guard in turn (`tools/wording-mutants.mjs`) and requires the named test to fail. `ci/mutants.py` changes the generated Japanese failure title, the English singular and value insertion and requires the crate's Rust tests to fail.
