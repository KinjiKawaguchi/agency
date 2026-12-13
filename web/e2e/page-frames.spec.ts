import { describeHeld, usePageRules } from './pageRun'

// The attempts of testdata/page-attempts.json against the frames a page makes to find a peer connection (R6), each in the app and in a control (web/e2e/pageRun.ts).
usePageRules()
describeHeld('page-frames.spec.ts')
