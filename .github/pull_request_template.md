Owner: <agent name>

<!-- The agent that owns this change: the merge daemon tells it when the pull request leaves the queue. The name is one of .github/agents.txt; a new agent's name is added there in the pull request that first uses it. -->

## Why

<!-- The motivation, short. -->

## What

<!-- What changes, in words a third reader understands. -->

## How

<!-- Only when the implementation needs explaining. Delete the section otherwise. -->

## Property and proof

<!-- Required when the change touches one of these; delete the section for screens, words and CI scripts (they keep tests and mutation).

     - Signatures, succession, admission of a key (crates/agency-proto, agent keys, claims): a Kani harness on the production function.
     - A lifecycle with states and concurrent steps (claims, pending root changes, the plugin runner's slots, the outbox): a model in spec/, checked
       by tla-model, with its names mapped to the code. Write it in Quint (.qnt) when the property is a safety property (an invariant); in TLA+ when it
       needs fairness, liveness or ENABLED. Either way TLC checks it, and each break in breaks.json must be caught.
     - A rule over all inputs that is not worth a model (no key in any error, every text printable, an order kept): a property test that
       generates the inputs.

     State the property the change keeps, name the proof that fails without the change, and say what is proved and what is assumed (its bounds),
     as docs/proto-proofs.md does. Break the line the proof protects and say that the proof fails. -->

Closes #N
