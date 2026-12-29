import { nativeInbox as nativeEn } from '@/i18n/en/nativeInbox'
import { nativeInbox as nativeJa } from '@/i18n/ja/nativeInbox'
import { en } from '@/i18n/en'
import { ja } from '@/i18n/ja'

/** The Android app takes its settings' words from the web's (`android/tools/settings-words.mjs`), and they quote the box of the confirmation. */
describe('the words of the confirmation before a decision', () => {
  it('quote the box’s agreed words exactly, in both languages', () => {
    expect(ja.desk.inbox.confirm.skip).toBe('次回から、この確認を表示しない（設定でいつでも戻せます）')
    expect(nativeJa.settings.hint).toContain(`「${ja.desk.inbox.confirm.skip}」`)
    expect(nativeEn.settings.hint).toContain(`“${en.desk.inbox.confirm.skip}”`)
  })
})
