import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// One set of parts draws a message and the box to write one, for the chat and for the comments of a request (shared/ui/message-row, shared/ui/write-box). A second set beside it would drift from the first.
const SRC = join(process.cwd(), 'src')
const ROW = 'shared/ui/message-row'
const BOX = 'shared/ui/write-box'

const files = (end: RegExp) => readdirSync(SRC, { recursive: true, encoding: 'utf8' }).filter((file) => end.test(file) && !/\.(?:test|stories)\./.test(file)).map((file) => ({ file, text: readFileSync(join(SRC, file), 'utf8') }))
const code = files(/\.tsx$/)
const styles = files(/\.css$/)
const using = (what: RegExp): string[] => code.filter(({ text }) => what.test(text)).map(({ file }) => file).sort()

describe('the parts of a message and of the box to write one', () => {
  it('draw the messages of the chat and the comments of a request', () => {
    expect(using(/from '@\/shared\/ui\/message-row'/)).toEqual(['features/conversation/ui/Entry.tsx', 'features/conversation/ui/Said.tsx', 'pages/inbox/ui/request/Feed.tsx', 'pages/inbox/ui/request/Post.tsx'])
  })

  it('draw the box of the chat, the one that stands there while the chat is read, and the box to comment', () => {
    expect(using(/from '@\/shared\/ui\/write-box'/)).toEqual(['features/conversation/ui/Composer.tsx', 'features/conversation/ui/states/Unread.tsx', 'pages/inbox/ui/decide/CommentComposer.tsx'])
  })

  it('are the only ones that draw a bubble, or a button with the sign of sending', () => {
    expect(using(/from '(?:@\/shared\/ui|\.)\/(?:bubble|message)'/)).toEqual([`${ROW}.tsx`])
    expect(using(/(?:icon|name)="send"/)).toEqual([`${BOX}.tsx`])
  })

  it('leave no field of their own to either box', () => {
    for (const file of ['features/conversation/ui/Composer.tsx', 'pages/inbox/ui/decide/CommentComposer.tsx']) {
      const text = code.find((one) => one.file === file)?.text
      expect(text, file).toMatch(/<WriteBox[\s\S]*<WriteField[\s\S]*<\/WriteBox>/)
      expect(text, file).not.toMatch(/<(?:Textarea|textarea)\b/)
    }
  })

  it('have their looks in one place each', () => {
    const drawing = (what: RegExp) => styles.filter(({ text }) => what.test(text)).map(({ file }) => file).sort()
    expect(drawing(/\[data-slot='write-box'\]\s*\{/)).toEqual([`${BOX}.css`])
    expect(drawing(/\.write-send\s*\{/)).toEqual([`${BOX}.css`])
    expect(drawing(/\.message-text\s*\{/)).toEqual([`${ROW}.css`])
    expect(drawing(/\[data-slot='(?:message|bubble|message-content|bubble-content)'\]\s*\{/)).toEqual([])
  })
})
