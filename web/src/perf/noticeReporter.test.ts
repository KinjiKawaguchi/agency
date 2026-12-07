import { afterEach, describe, expect, it, vi } from 'vitest'
import type { TestCase, TestResult } from '@playwright/test/reporter'
import NoticeReporter from '../../e2e/noticeReporter'
import { NOTICE_ATTACHMENT } from './loadNotice'

const attachment = (name: string, text: string) => ({ name, contentType: 'text/plain', body: Buffer.from(text) })
const resultOf = (...attachments: ReturnType<typeof attachment>[]) => ({ attachments }) as unknown as TestResult

describe('the reporter that prints the notices of a test', () => {
  afterEach(() => vi.restoreAllMocks())

  const printed = (result: TestResult): string[] => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true)
    new NoticeReporter().onTestEnd({} as TestCase, result)
    return write.mock.calls.map(([text]) => String(text))
  }

  it('prints a notice attached to the test on a line of its own, so that GitHub reads it as a command', () => {
    expect(printed(resultOf(attachment(NOTICE_ATTACHMENT, '::notice title=Web client load::cold firstDeskMs=1')))).toEqual(['\n::notice title=Web client load::cold firstDeskMs=1\n'])
  })

  it('prints nothing for an attachment of another name, or for none', () => {
    expect(printed(resultOf(attachment('screenshot', '::notice::x')))).toEqual([])
    expect(printed(resultOf())).toEqual([])
  })

  it('prints each notice of a test, in the order they were attached', () => {
    expect(printed(resultOf(attachment(NOTICE_ATTACHMENT, '::notice::a'), attachment(NOTICE_ATTACHMENT, '::notice::b')))).toEqual(['\n::notice::a\n', '\n::notice::b\n'])
  })
})
