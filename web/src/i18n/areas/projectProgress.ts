// The words of the bars of each project's progress on the タスク tab, loaded by the files that read them (see ../registry.ts).
import { projectProgress } from '../en/projectProgress'
import { projectProgress as jaProjectProgress } from '../ja/projectProgress'
import { registerWords } from '../registry'

registerWords('projectProgress', { en: projectProgress, ja: jaProjectProgress })
