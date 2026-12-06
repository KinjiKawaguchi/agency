import type { Reporter, TestCase, TestResult } from '@playwright/test/reporter'
import { NOTICE_ATTACHMENT } from '../src/perf/loadNotice'

/**
 * Prints each attachment a test made under the name `workflow-notice` as a line of its own, which GitHub reads as a workflow command: an annotation of the check run. A test's own
 * output is not in the log of a run that passes (the `github` reporter prints a failure only), and this reporter runs in the process whose output the log is made of.
 */
export default class NoticeReporter implements Reporter {
  onTestEnd(_test: TestCase, result: TestResult): void {
    for (const attachment of result.attachments) {
      if (attachment.name === NOTICE_ATTACHMENT && attachment.body !== undefined) process.stdout.write(`\n${attachment.body.toString('utf8')}\n`)
    }
  }
}
