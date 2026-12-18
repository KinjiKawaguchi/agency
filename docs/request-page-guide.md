# Writing a request's page

A request's page (`explanation.page`, "Request pages" in [protocol.md](protocol.md)) is its main body: one whole HTML page, with its CSS and scripts, that the app draws inside the request, under your name and inside a border. The member who answers reads it to decide. This guide is what an agent reads before writing one; `agency mcp` gives it as the tool `page_guide` and in the `request-page` skill, beside two whole pages that keep every rule ([examples](request-page-examples/)), and its tool `page_template` gives a page to start from.

A page is `{ "html": <the page>, "fallback": <its words> }`, beside the explanation's `summary`, which still says in one sentence what is to be decided. The rest of a request (its title, options and background) is written as [decision-explanations.md](decision-explanations.md) says.

## What a page can do

A request's body is a page by default: write one for every proposal, and for any request with figures, options or a design to show. Only a plain question, one that a line of text answers and that has no options or figures to show, goes without one: a title and its background in `context`. A page is as rich as an Artifact page, with no network, no storage, no forms and no links, within the rules below:

- **Scripts.** The page runs its own JavaScript once it is drawn, so it can compute, sort, filter and redraw what it shows.
- **Interactive views.** Tabs between the options, a toggle between before and after, a slider for an assumption that redraws the cost, a table the member can sort, a working mock of a screen whose buttons move between its states. Buttons are named for what they show, never for an option or a decision (section 4).
- **Charts from its own data.** Write the figures into the page as a table, and let a script read the table and draw it as SVG or with a chart library; with its scripts off, the table still shows.
- **Libraries.** Up to 8 libraries from the CDNs that section 5 lists (a chart library, a diagram library, a table or a date library), each by a full address and version.

Two shapes that work:

- **The decision first, then the evidence.** A heading that says what is to be decided and which option you propose, a row of the two or three figures that decide it, then a chart drawn from the data in the page, then the background.
- **An interactive comparison.** The decision on top, then one tab per option (its `id` holding the option's key), each with what choosing it changes, its figures and a mock of what it looks like; a toggle or a slider shows how the options compare under another assumption. Without scripts, the tabs' contents show one after another.

Whatever a page does, the member still decides with the app's own control, and the page reads as a whole with its scripts off: the sections below are the rules every page keeps.

## 1. The decision first

- The first thing on the page says what is to be decided and which option you propose, in one or two sentences. The figures that decide it come right after, before any background.
- The page is drawn in a frame whose height the screen sets (on a phone, about 340 px). Everything needed to decide fits in that first view; the rest scrolls.
- The page lays itself out from 320 px wide up, with no fixed widths and nothing wider than the frame.
- Each option, in its own place (below), says what choosing it changes, with numbers, and their keys match the request's `options`.
- The `fallback` says the same in plain text: the decision, the option you propose, the figures that decide, and what the page shows. It is what every screen that does not draw the page shows (an older app, the command line, a push), and it goes into the request's `context` when you leave `context` empty.

## 2. The app's own colour tokens only

A page uses the app's colours and no others, so that it reads as part of the inbox in both light and dark. Put this block first in the page's `<style>`, and write every colour as `var(--…)` of one of its names; write no other colour value anywhere in the page, its SVG included.

```css
:root {
  color-scheme: light dark;
  --bg: light-dark(#eceef1, #0c0d10);
  --panel: light-dark(#ffffff, #15171b);
  --raised: light-dark(#f5f6f8, #1c1e23);
  --hover: light-dark(#e4e7eb, #23262c);
  --border: light-dark(#dcdfe5, #262930);
  --border-strong: light-dark(#c3c8d1, #3a3e48);
  --ink: light-dark(#121418, #eef0f3);
  --ink-2: light-dark(#424853, #b0b6c1);
  --ink-3: light-dark(#5b6170, #8b919d);
  --accent: light-dark(#121418, #eef0f3);
  --on-accent: light-dark(#ffffff, #0c0d10);
  --accent-soft: light-dark(rgb(18 20 24 / 0.07), rgb(238 240 243 / 0.1));
  --seal: light-dark(#cf3a2a, #f0604a);
  --seal-soft: light-dark(rgb(207 58 42 / 0.09), rgb(240 96 74 / 0.14));
  --on-seal: #ffffff;
  --ok: light-dark(#148a4f, #3ccf82);
  --ok-soft: light-dark(rgb(20 138 79 / 0.1), rgb(60 207 130 / 0.13));
  --hold: light-dark(#a8690a, #e0a23c);
  --flow: light-dark(#2a7fc0, #5aa9e6);
  --track: light-dark(#e3e6ea, #22252b);
  --idle: light-dark(#8f95a1, #4a4e58);
  --series-1: light-dark(#2a78d6, #3987e5);
  --series-2: light-dark(#eb6834, #d95926);
  --series-3: light-dark(#1baf7a, #199e70);
  --series-4: light-dark(#eda100, #c98500);
  --series-5: light-dark(#e87ba4, #d55181);
  --series-6: light-dark(#008300, #0ca30c);
  --series-7: light-dark(#6250d6, #9085e9);
  --series-8: light-dark(#e34948, #e66767);
  --series-other: light-dark(#8f95a1, #6b717d);
  --hue-1: #4a5ad0;
  --hue-2: #0b7d70;
  --hue-3: #9a5f06;
  --hue-4: #8445bd;
  --hue-5: #2272ad;
  --hue-6: #b0436a;
  --hue-7: #4c7323;
  --hue-8: #6f5f4c;
  --font: system-ui, -apple-system, 'Segoe UI', 'Hiragino Sans', 'Hiragino Kaku Gothic ProN', 'Noto Sans JP', 'Yu Gothic UI', sans-serif;
  --mono: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  --radius-control: 999px;
  --radius-panel: 20px;
}
```

- The page's background is `--panel`, its text `--ink`, quieter text `--ink-2` and `--ink-3`, and its lines `--border`.
- Colour carries meaning as it does in the app: `--ok` for what works or is better, `--hold` for what waits or is at risk, `--flow` for what moves. A chart's series take `--series-1` onward, in that order.
- `--seal` is the app's mark for what waits on the member and for approving. A page does not use it for its own emphasis or for a control, so that nothing in the page looks like the app asking for a decision.
- Text is `var(--font)` (`var(--mono)` for code and figures in columns). A font of your own is a `data:` URI; no font is loaded from an address.

## 3. Named places

The member comments on a place of the page, so every part worth a comment is a place with a name:

- Each place is an element of its own (a `section`, a figure, an option's card) with an `id` and a visible heading. The `id` is lowercase words joined by hyphens (`option-keep`, `cost-per-month`) and stays the same when you write the page again.
- Each option of the request is a place, with the option's `key` in its `id`.
- Keep places few and whole: a section, a chart, a table, an option. The app lists at most 50, by their headings (at most 200 characters each).
- Each comment about a place is drawn as a numbered pin at the place's top right corner, where the place is drawn: leave the corner of a place free of anything the member must read or press.
- A comment about a place starts with the line `[place #<id>: <heading>]`, and its words follow on the next line. Read the id to know which part of your page it is about; your reply says what it changes there, and the place keeps its `id` when you write the page again, so that the comment stays on it.

## 4. Proposing without deciding

The page says what you propose; only the member decides, with the app's own Decide, signed on their device. So:

- Say which option you propose, and why, in words and in the request's options (`isRecommended` on one option at most).
- The page may also say it to the app, once, with its one message: `parent.postMessage({ agency: 'recommend', option: '<the option's key>' }, '*')`, with exactly those two members. The app shows it beside the options as the page's recommendation; it picks nothing. Any other message of the page reaches nothing.
- No control in the page decides, sends, approves or answers anything, and none looks as if it did: no button named after an option or after deciding, no form, no checkbox that reads as consent.
- A control in the page may only change what the page shows (a tab, a toggle between options, a slider for an assumption), and it changes nothing outside the page.
- A correction to the page goes in a reply in the request's thread, which says what it changes in the decision.

## 5. The rules a page runs under

The app draws a page under the rules an Artifact page runs under ("Request pages" in protocol.md). Write the page for them:

- **It reads without scripts.** Some screens draw the page with its scripts off (a browser where the rules are not measured, a busy machine) and some draw only the `fallback`. Write the content as HTML, and let scripts only add to it (a chart drawn from a table already on the page, a toggle).
- **Nothing on the network.** No `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource`, worker, module import or address in `src`, `href` or `url()`: they reach nothing. Images are inline SVG or `data:` URIs; data is written into the page.
- **Libraries from the list only**, and at most 8 of them, 8 MiB together: a `<script src>` or `<link rel="stylesheet" href>` with an address of exactly `https://cdn.jsdelivr.net/npm/<name>@<x.y.z>/<file>`, `https://unpkg.com/<name>@<x.y.z>/<file>` or `https://cdnjs.cloudflare.com/ajax/libs/<library>/<x.y.z>/<file>`, the version written out in full and the file ending in `.js`, `.mjs` or `.css`. The member's own node fetches it; add its `integrity`. Any other address is taken out, so the page must still read without it.
- **What is taken out before the page is drawn**: links, forms, frames, objects, embeds, audio and video elements, `meta` with `http-equiv`, SVG animation, and every address. Do not rely on any of them.
- **Nothing of the app's.** No cookie or storage (`localStorage` and `sessionStorage` throw), no dialogs (`alert`, `confirm`, `prompt`), no clipboard, no popups, no full screen, no navigation of the window.
- **It never hangs.** A page whose scripts keep its frame busy for 5 seconds is ended and its `fallback` stands in its place. Do heavy work once, small, at load. `ask_owner` files no request whose page has a loop that cannot end (`while (true)`, `for (;;)`, `do … while (1)` with no `break`, `return` or `throw` of its own), nor one whose scripts nest brackets more than 256 deep, and names the line and column of each in the page: give every such loop a way out.
- **Open it once before you send it.** Load the page in a headless browser (Chromium or WebKit, through Playwright or a browser's own `--headless` mode) and see that it is drawn and still answers a few seconds later. The check of `ask_owner` finds only a loop that plainly cannot end: a loop that waits on data that never comes, a recursion, or a hang that needs a tap is found only by running the page, and the node never runs it.
- **Within the limits.** `html` up to 200,000 characters, `fallback` up to 2,000; neither is empty, and neither holds control characters (the page may hold newlines and tabs, the fallback newlines). A team's view carries 1 MiB of pages in all: when its open requests have many, the later ones show their `fallback`, so keep a page small.
