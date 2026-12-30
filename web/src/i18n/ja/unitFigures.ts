import type { Messages } from '../en'

export const unitFigures: Messages['unitFigures'] = {
  unknown: '分からない',
  met: '達成',
  late: (days) => `期限を${days}日過ぎています`,
  until: (date) => `${date}まで`,
  left: (days) => `・あと${days}日`,
  reach: (percent) => `目標まで ${percent}%`,
  aboveTarget: (unit, value) => `${unit}の目標 ${value}`,
  better: '良くなった',
  worse: '悪くなった',
  same: '変化なし',
  since: (date) => `${date}から`,
  works: '終わった仕事の効果',
  worksAboutLabel: '終わった仕事の効果の説明',
  worksAbout: '仕事が終わる前と、終わって14日たった後の数字です。同じ時期の変化なので、その仕事が理由とは限りません。',
  workAboutLabel: (work) => `「${work}」の数字の説明`,
  finished: (team, date) => `${team}・${date}に完了`,
  readableFrom: (date) => `${date}に分かります`,
  metCount: (count) => `達成 ${count}`,
  lateCount: (count) => `期限切れ ${count}`,
  unknownCount: (count) => `分からない ${count}`,
}
