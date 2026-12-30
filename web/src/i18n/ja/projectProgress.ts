// タスクタブの、プロジェクトごとの進みの棒 (#2029)。プロジェクトに 件 は使わない。
import type { Messages } from '../en'

export const projectProgress: Messages['projectProgress'] = {
  what: '進み',
  label: 'プロジェクトごとの、この 24 時間の進み',
  historyOf: (project) => `${project}の進みの推移`,
  projects: (count) => `${count} プロジェクト`,
  windows: {
    lastHour: '1 時間以内',
    between: (from, to) => `${from}〜${to} 時間前`,
  },
  pickedStalled: (projects, hours) => `${hours} 時間、進みがない ${projects} プロジェクト`,
  clear: '選択を外す',
  rampFrom: (hours) => `${hours} 時間前`,
  rampTo: '今',
  lastMove: (duration) => `${duration}前`,
  noMove: (hours) => `${hours} 時間より前`,
  stalled: (hours) => `${hours} 時間、進みがありません`,
  waiting: (count) => `待っているプルリクエスト: ${count}`,
  tasksCaption: (done, total) => `完了 ${done} / ${total}`,
  tasksOf: (title, done, total, inDay) => `${title}、タスク ${total} 件のうち ${done} 件が完了、うち ${inDay} 件はこの 24 時間`,
  doneOf: (title, done, total) => `${title}、タスク ${total} 件のうち ${done} 件が完了`,
  doneSegment: (window, tasks) => `${window}、完了 ${tasks} 件`,
  doneBefore: (tasks) => `24 時間より前、完了 ${tasks} 件`,
  pickedDone: (window, tasks, projects) => `${window}、完了 ${tasks} 件、${projects} プロジェクト`,
  failed: '進みを読み込めませんでした。',
  reload: '進みを読み込み直す',
  teamUnread: 'このチームの進みを読み込めませんでした。',
  cut: '一度に読み切れないほど動いたチームがあり、古い時間帯は実際より少なく数えています。',
  open: (title) => `${title} を開く`,
}
