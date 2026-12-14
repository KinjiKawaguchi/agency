import { describeHeld, usePageRules } from './pageRun'

// The attempts of testdata/page-attempts.json against the permissions, the windows, the clipboard and the navigation a page asks for (R7 to R12), each in the app and in a control (web/e2e/pageRun.ts).
usePageRules()
describeHeld('page-reach.spec.ts')
