// Every area, for a test or a tool that needs the whole catalog (`en/index.ts`, `ja/index.ts`) or that renders a part of the app without the page that loads its words: the files of this folder, found
// and not listed, so that a new area is its own file and nothing else.
import.meta.glob(['./*.ts', '!./all.ts', '!./*.test.ts'], { eager: true })
