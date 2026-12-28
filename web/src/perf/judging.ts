// The one switch for the limits of web/budget/: the ceilings (scripts/check-budget.ts), the growth of a pull request (scripts/check-growth.ts) and the load
// test (e2e/load.spec.ts) all read it here. The app itself never does.

/** `judge`: what is over a limit fails. `record`: it is printed beside its limit and passes. The limits are the same numbers in both. */
export type Judging = 'judge' | 'record'

/**
 * No release is made while this says `record` (docs/releasing.md, step 7). It holds for what the client weighs. The time to the first desk is only recorded here, whatever this says:
 * one reading of it fails by chance, so many are judged together before a release (scripts/ci/judge_load.py).
 */
export const JUDGING: Judging = 'judge'

/** Which of the readings over a limit fail the check. */
export const failing = (over: readonly string[], judging: Judging): string[] => (judging === 'judge' ? [...over] : [])

/** Which of them are only told. */
export const recorded = (over: readonly string[], judging: Judging): string[] => (judging === 'record' ? [...over] : [])
