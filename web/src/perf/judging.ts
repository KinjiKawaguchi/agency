// The one switch for the limits of web/budget/: the ceilings (scripts/check-budget.ts), the growth of a pull request (scripts/check-growth.ts) and the load
// test (e2e/load.spec.ts) all read it here. The app itself never does.

/** `judge`: what is over a limit fails. `record`: it is printed beside its limit and passes. The limits are the same numbers in both. */
export type Judging = 'judge' | 'record'

/** `record` while the screens are rebuilt. 0.27.0 is not released before this says `judge` again and every limit is met (docs/releasing.md, step 7). */
export const JUDGING: Judging = 'record'

/** Which of the readings over a limit fail the check. */
export const failing = (over: readonly string[], judging: Judging): string[] => (judging === 'judge' ? [...over] : [])

/** Which of them are only told. */
export const recorded = (over: readonly string[], judging: Judging): string[] => (judging === 'record' ? [...over] : [])
