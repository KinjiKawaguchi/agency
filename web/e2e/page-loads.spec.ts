import { describeHeld, usePageRules } from './pageRun'

// The attempts of testdata/page-attempts.json against what a page loads, imports and sends (R3 to R5), each in the app and in a control (web/e2e/pageRun.ts).
usePageRules()
describeHeld('page-loads.spec.ts')
