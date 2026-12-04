------------------------- MODULE MessageSigning -------------------------
EXTENDS Naturals, TLC

VARIABLES phase, editor, frozen, context, key, cancelled, settled, operation,
          signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope
vars == <<phase, editor, frozen, context, key, cancelled, settled, operation,
          signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>

Init == /\ scope \in 0..1 /\ frozenScope = 2 /\ promptScope = 2 /\ signedScope = 2
        /\ label \in 0..1 /\ prompt = 2
        /\ phase = "idle" /\ editor = 0 /\ frozen = 0
        /\ context = 0 /\ key = 0 /\ cancelled = FALSE /\ settled = FALSE
        /\ operation = 2 /\ signed = 2 /\ handed = FALSE
        /\ validAtSign = FALSE /\ validAtHandoff = FALSE /\ settlements = 0

Start == /\ phase = "idle" /\ context = 0 /\ key = 0 /\ ~cancelled
         /\ frozenScope' = scope /\ promptScope' = scope
         /\ frozen' = editor /\ prompt' = editor /\ phase' = "prompt"
         /\ UNCHANGED <<editor, context, key, cancelled, settled, operation,
                        signed, handed, validAtSign, validAtHandoff, settlements, label, scope, signedScope>>
Edit == /\ editor' = 1 - editor
        /\ UNCHANGED <<phase, frozen, context, key, cancelled, settled, operation,
                       signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>
ChangeContext == /\ context = 0 /\ context' = 1
                 /\ UNCHANGED <<phase, editor, frozen, key, cancelled, settled, operation,
                                signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>
ChangeKey == /\ key = 0 /\ key' = 1
             /\ UNCHANGED <<phase, editor, frozen, context, cancelled, settled, operation,
                            signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>
Cancel == /\ ~cancelled /\ cancelled' = TRUE /\ settled' = TRUE
          /\ UNCHANGED <<phase, editor, frozen, context, key, operation,
                         signed, handed, validAtSign, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>

\* Zero denotes the exact authorized CryptoObject; one is a substituted operation.
Callback(op) == /\ phase = "prompt" /\ ~settled
                /\ settled' = TRUE /\ operation' = op /\ settlements' = settlements + 1
                /\ UNCHANGED <<phase, editor, frozen, context, key, cancelled,
                               signed, handed, validAtSign, validAtHandoff, label, prompt, scope, frozenScope, promptScope, signedScope>>
Valid == context = 0 /\ key = 0 /\ ~cancelled
Complete == /\ phase = "prompt" /\ settled
            /\ Valid /\ operation = 0
            /\ signedScope' = frozenScope
            /\ phase' = "completed" /\ signed' = frozen /\ validAtSign' = Valid
            /\ UNCHANGED <<editor, frozen, context, key, cancelled, settled, operation,
                           handed, validAtHandoff, settlements, label, prompt, scope, frozenScope, promptScope>>
Handoff == /\ phase = "completed" /\ Valid
           /\ phase' = "returned" /\ handed' = TRUE /\ validAtHandoff' = Valid
           /\ UNCHANGED <<editor, frozen, context, key, cancelled, settled, operation,
                          signed, validAtSign, settlements, label, prompt, scope, frozenScope, promptScope, signedScope>>
ChangeLabel == /\ label' = 1 - label
               /\ UNCHANGED <<phase, editor, frozen, context, key, cancelled, settled, operation,
                              signed, handed, validAtSign, validAtHandoff, settlements, prompt, scope, frozenScope, promptScope, signedScope>>
ChangeScope == /\ scope' = 1 - scope
               /\ UNCHANGED <<phase, editor, frozen, context, key, cancelled, settled, operation,
                              signed, handed, validAtSign, validAtHandoff, settlements, label, prompt,
                              frozenScope, promptScope, signedScope>>
Next == ChangeScope \/ ChangeLabel \/ Start \/ Edit \/ ChangeContext \/ ChangeKey \/ Cancel
        \/ (\E op \in 0..1 : Callback(op)) \/ Complete \/ Handoff
Spec == Init /\ [][Next]_vars

TypeOK == /\ scope \in 0..1 /\ frozenScope \in 0..2 /\ promptScope \in 0..2 /\ signedScope \in 0..2
          /\ label \in 0..1 /\ prompt \in 0..2
          /\ phase \in {"idle", "prompt", "completed", "returned"}
          /\ editor \in 0..1 /\ frozen \in 0..1 /\ context \in 0..1 /\ key \in 0..1
          /\ operation \in 0..2 /\ signed \in 0..2 /\ settlements \in Nat
          /\ cancelled \in BOOLEAN /\ settled \in BOOLEAN /\ handed \in BOOLEAN
          /\ validAtSign \in BOOLEAN /\ validAtHandoff \in BOOLEAN
PromptNamesSignedScope == /\ (phase # "idle" => promptScope = frozenScope)
                         /\ (signedScope # 2 => signedScope = promptScope)
PromptNamesSignedRecipient == phase # "idle" => prompt = frozen
FrozenBody == signed # 2 => signed = frozen
SameOperation == signed # 2 => operation = 0
CheckedCompletion == signed # 2 => validAtSign
CheckedHandoff == handed => validAtHandoff
AtMostOneCallback == settlements <= 1
=============================================================================
