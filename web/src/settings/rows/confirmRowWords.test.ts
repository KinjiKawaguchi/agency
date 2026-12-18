import { en } from '../../i18n/en'
import { ja } from '../../i18n/ja'
import { ROWS } from './index'

/** The security group is the browsers, then the confirmation before a decision, then the recovery key: the owner's answer to agency#3635 (item F). */
describe('the row of the confirmation before a decision', () => {
  it('stands in the security group between the browsers and apps and the recovery key', () => {
    expect(ROWS.filter((row) => row.group === 'security').map((row) => row.id)).toEqual(['browsers', 'confirm', 'recoveryKey'])
  })

  it('keeps its name, 決める前の確認', () => {
    expect(ja.desk.inbox.settings.title).toBe('決める前の確認')
    expect(ROWS.find((row) => row.id === 'confirm')?.title(ja)).toBe('決める前の確認')
  })

  it('says the box’s agreed words exactly where its detail names the box, in both languages', () => {
    expect(ja.desk.inbox.confirm.skip).toBe('次回から、この確認を表示しない（設定でいつでも戻せます）')
    expect(ja.desk.inbox.settings.hint).toContain(`「${ja.desk.inbox.confirm.skip}」`)
    expect(en.desk.inbox.settings.hint).toContain(`“${en.desk.inbox.confirm.skip}”`)
  })
})
