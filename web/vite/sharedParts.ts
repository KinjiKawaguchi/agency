/** Some small files of `src/` that are built into one file. */
interface SharedPart {
  name: string
  files: readonly string[]
}

/**
 * The small helpers that the inbox shares with other pages, put together by which pages open with them. Left to itself, the build gives each helper that two pages share a file of its own,
 * of a few hundred bytes, and the browser asks for every one of them before it draws the first request. A page that opens with one file of a part takes the others of the part along, so a
 * part holds only what nearly the same pages use: what a page may weigh is in `web/budget/`.
 */
export const sharedParts: readonly SharedPart[] = [
  // The inbox, the opened request, a new task and the chat: how an answer is made and signed.
  { name: 'signing', files: ['shared/signed-text/index.ts', 'shared/signed-text/time.ts', 'shared/signed-text/canonical.ts', 'shared/signed-text/signing.ts', 'entities/device-key/model/signingState.ts', 'features/sign-decision/index.ts', 'features/sign-decision/model/envelope.ts', 'features/sign-decision/model/useDecide.ts'] },
  // The inbox and the opened request. The opened request reads these without the whole inbox.
  {
    name: 'requestReading',
    files: [
      'pages/inbox/model/kinds.ts',
      'pages/inbox/model/placedComment.ts',
      'pages/inbox/ui/decide/actions.ts',
      'pages/inbox/ui/request/explanation/useRichRequests.ts',
      'features/confirm-before/index.ts',
      'features/confirm-before/model/confirmBefore.ts',
    ],
  },
  // The inbox and the organization: the changes that are held with the sentences that say them, and the recoveries under way, with the rows of a list of many.
  {
    name: 'heldNames',
    files: [
      'entities/root-change-wording/index.ts',
      'entities/root-change-wording/model/describe.ts',
      'entities/root-change-wording/model/names.ts',
      'entities/root-change-wording/model/useHeldNames.ts',
      'features/recovery/index.ts',
      'features/recovery/model/recoveries.ts',
      'features/recovery/model/recoveryKeys.ts',
      'features/recovery/model/useRecoveryKeys.ts',
      'features/recovery/ui/RecoveryNotice.tsx',
      'shared/ui/notice-things.tsx',
    ],
  },
  // Every page that writes: what is refused, and what a text and an id may be.
  { name: 'writeFailure', files: ['api/writeFailure.ts', 'shared/refusalCode.ts', 'shared/messageLimit.ts', 'shared/idForm.ts', 'shared/lib/placeId.ts'] },
  // The pages with a list for each organization, and a part that opens to the whole page. Its stylesheet takes the few rules of the notice of a recovery and of a list of many along.
  {
    name: 'whole',
    files: ['shared/orgChoice.ts', 'shared/whole/useEscape.ts', 'shared/whole/useWhole.ts', 'shared/whole/WholeButton.tsx', 'shared/whole/whole.css', 'features/recovery/ui/recovery.css', 'shared/ui/notice-list.css'],
  },
]
