# Desktop: one message to an agent

`Sending.tla` models `Sending` in `desktop/crates/desktop-talk/src/send.rs`: one send of a message from the desktop app, from the person's press to the node's answer. The model's names are mapped to the code in the header of the file.

What it keeps (each is an invariant of `Sending.cfg`, and each has a deliberate break in `breaks.json` that TLC must find a counterexample to):

| Invariant | Property | Where the code keeps it |
| --- | --- | --- |
| `OneAskPerSend` | The provider is asked once for each send; an answer with no signature asks nobody again. | `Sending::begin` is the only `Effect::Ask`; `unsigned` goes to `Failed`. |
| `PostsAreSigned` | Nothing is posted before a signature. | `Sending::signed` is the first `Effect::Post`. |
| `PostsAreTheFirstSignature` | Every post of an id has the time and the bytes of the id's first signature. | `signed` keeps the bytes; `retry` and `posted` copy them and the time. |
| `NoResendAfterTheLimit` | A message is not posted again once it is over the hour. The first post follows the signature at once and looks at no clock: one signed after the hour is refused by the node. | `Sending::retry` and `MAX_AGE_SECONDS`. |
| `ResendOnlyAfterBusyOrSilence` | A post again follows only a busy node or no answer; a refusal, a sign-in that is gone, an account the node does not take and an expiry end that message. | `Sending::retry`'s pattern. |
| `DraftKept` | A cancel or a failure keeps what was written; only a taken message empties the composer. | `write_again` gives the draft back; `finished` is the only empty. |

What it assumes and leaves out: the bytes are `desktop-decide`'s `message_body`, kept once (property tests there); a node takes a copy of the same bytes as the same message (the node's own tests); an id is made fresh for each send, so the model's send number stands for it (`begin` refuses the id of the send before); one send at a time; the words of each failure.

Bounds: three sends, a clock of three ticks, a limit of one tick (so a message is posted again within the limit and past it).

The model of the decision's own signing in the desktop app is `../desktop-deciding`.
