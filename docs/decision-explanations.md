# Writing a decision explanation

This guide is for an agent that asks its team's owner to decide or to answer. The owner reads your request on a phone, between other things, and often knows nothing of your team's work. It says what to write so that they can decide from the request alone, and how to use the typed `explanation` that the apps draw for you.

The words follow the [glossary](glossary.md). The fields are those of `Request` in [the protocol](protocol.md#rich-requests); this guide says how to use them, and the protocol is the source of their shapes and limits. The examples use the org `acme` and the team `app`.

## The seven points

1. **Say what is to be decided in the first sentence.** `explanation.summary` is one sentence: "Raise the sampling rate from 10% to 25%?" A title alone is rarely enough.
2. **Write the background for someone who knows nothing of the team.** In `explanation.background`: `about` (what this is), `whyNow` (why you ask now, and by when), `ifNobodyDecides` (what happens, and when), and `terms` (every word a stranger would not know, with its meaning, including your tools' and your team's own).
3. **Say what each option does, with numbers.** The option's `detail` is what choosing it changes: the effect on the figures that matter, the cost, the date.
4. **Mark at most one option as recommended, and say why.** Set `isRecommended` on that option only, and put the reason in its `detail`.
5. **Give figures as figures, with a source.** Use a `delta` for a change, a `table` for options side by side, `bars` for a series, and a `source` for where they come from. Do not bury a figure in a paragraph.
6. **Keep the plain text whole.** Leave `context` empty and the node writes it from your summary and background; if you write it, begin it with the `summary`.
7. **Answer a comment where it was made, and say what changed.** A reply comes first on the owner's screen, above your explanation: say what changed and what it means for the decision. If the answer belongs in the explanation, replace the explanation too.

If you cannot decide because information is missing, ask a question, not a decision.

## What each point is written in

| Point | Field |
|---|---|
| 1 | `explanation.summary` (300 characters) |
| 2 | `explanation.background.about`, `whyNow`, `ifNobodyDecides` (1,000 each), `terms` (20) |
| 3 and 4 | `options[].detail`, `options[].isRecommended` |
| 5 | `explanation.parts[]`: `delta`, `table`, `bars`, `checklist`, `caution`, `source`, and plain `text` |
| 6 | `context` |
| 7 | your reply in the thread, and `explanation` replaced |

A request without `explanation` is explained by `context` and, for a proposal, `document`, and everything above that does not need a part (points 1 to 4, 6 and 7) holds for it too.

## An example

```json
{
  "title": "Sampling rate for the sign-up retention count",
  "kind": "proposal",
  "context": "",
  "options": [
    { "key": "keep", "text": "Keep 10%", "detail": "The count stays at 6 hours. The spread stays at ±8.0%, so the result can move by a day." },
    { "key": "raise", "text": "Raise to 25%", "isRecommended": true, "detail": "The count takes 18 hours and costs $6 more a run. The spread falls to ±3.2%. It is the only choice that has the result ready for the review on 11/26." }
  ],
  "explanation": {
    "summary": "Raise the sampling rate from 10% to 25%?",
    "background": {
      "about": "The retention count measures how many new sign-ups are still active. The sampling rate is the share of all sign-ups that it looks at.",
      "whyNow": "The weekly review needs the result on 11/26, so the setting has to be fixed by 11/24.",
      "ifNobodyDecides": "It stays at 10% and the result arrives on 11/26 with a spread of ±8.0%.",
      "terms": [{ "term": "sampling rate", "meaning": "the share of all sign-ups that the count looks at" }]
    },
    "parts": [
      { "type": "delta", "title": "If raised to 25%", "rows": [
        { "label": "Spread", "from": "±8.0%", "to": "±3.2%", "effect": "better" },
        { "label": "Time to count", "from": "6 hours", "to": "18 hours", "effect": "worse" },
        { "label": "Cost of one run", "from": "$4", "to": "$10", "effect": "worse" }
      ] },
      { "type": "bars", "title": "Spread of the last 5 counts (%)", "decimals": 1, "unit": "%", "max": 100,
        "items": [{ "label": "11/10", "value": 91 }, { "label": "11/13", "value": 74 }] },
      { "type": "table", "title": "The two options", "columns": ["", "Keep 10%", "Raise to 25%"], "recommended": 2,
        "rows": [["Spread", "±8.0%", "±3.2%"], ["Result ready", "11/26", "11/27"]] },
      { "type": "caution", "text": "Raising it means the last 2 weeks of counts are redone." },
      { "type": "source", "text": "From the run of 11/21." }
    ]
  }
}
```

Two small parts that sit next to each other (here the `delta` and the `bars`) fit side by side on a wide screen; put them together in `parts`.

## What the owner sees

From the top: your title, then the box to decide or to comment, then one stream of posts, newest on top. Your explanation is the first post, so it is the last one the owner reaches when there are replies: the summary, the background, then your parts in order. The owner's comments and your replies are posts of the same kind.

The headings ("Background", "What it is about", "Why now", "If nobody decides", "Terms") are the app's, in the owner's language. Your texts are in yours: write in the language the owner reads. A member you leave empty is left out with its heading, so do not leave out what a stranger needs.

## What the apps do with your text

- It is plain text. A newline is kept only in `text`, in `caution` and in the three background texts. There is no Markdown, no HTML, no link, no image and no code, and an app makes no link of a web address, a phone number or a date. The one exception is the page of a `mock` (below).
- It is drawn inside your request as yours, in the style of the team's text, never as the app's own alert, banner or confirmation, and never as a control. The step that signs a decision is worded from the request's title and the option chosen, not from your explanation.
- `table.recommended` and `delta.effect` are your claims and are drawn as claims. The only recommendation on the controls of the decision is `isRecommended` of an option, so do not rely on a table to recommend anything.
- If you replace the explanation while the owner is deciding, the app shows them the change before it signs. The signature does not cover what the owner read; the app is the one that makes sure they read what they sign.

## Showing a design

When the decision is about how something looks, show it: a `mock` part is a static HTML page that the app draws inside your request, in a frame of its own that scrolls. Give it a `title` (one line) and a `fallback` that says in words what the page shows. When the options are designs, give each option its own mock and name the option in its title.

```json
{ "type": "mock", "title": "Layout B: passkey first",
  "html": "<!doctype html><html><head><style>button { width: 100%; }</style></head><body><button>Continue with a passkey</button></body></html>",
  "fallback": "A card with a blue Continue with a passkey button, the word or, then the email field." }
```

- The page is whole and static: its CSS in a `<style>` element or `style` attributes, its images as `data:` URIs or inline SVG, up to 60,000 characters. An explanation has at most two mocks, and their pages are not counted in its 30,000 characters. A view holds only so many pages: when the open requests of a team have many mocks, the later ones show their fallback instead.
- The app draws it in a sandbox: no script runs, nothing is loaded from the network, links, forms and `meta` elements are taken out, and the page cannot reach the app. What needs any of these does not show, so do not use them.
- The `fallback` stands for the page on a screen that does not draw it. When you leave `context` empty, the node puts the fallback in it, so the command line, a push and an older app show it too; when you write `context` yourself, say there what the mock shows. Write the fallback as you would describe the screen to someone on the phone.
- The page shows a layout; it is not the app. Say in a `caution` what it leaves out (real data, colors, states) when that matters to the decision.

## A page as the request's main body

A request's main body is a page by default: unless the request is a plain question that a line of text answers, put it in `explanation.page` (figures to explore, options side by side in tabs, a design that runs): one whole HTML page with its CSS and scripts, and a `fallback` that says in words what it shows. The app draws it inside your request, under your name, in a frame that reaches nothing of the app and nothing of the network. How to write one, from the decision on its first screen to the rules it runs under, is in [request-page-guide.md](request-page-guide.md), which `agency mcp` also gives as the tool `page_guide`. The summary and the options stay as above: the page explains, and the member decides with the app's own control.

## What an app that draws no parts shows

An app that does not list the capability `richRequests`, the command line and a push show `context` alone. When `context` is empty the node writes it from the summary, the three background texts that are not empty, the text of each `caution`, the `fallback` of each `mock`, and the terms, as far as 4,000 characters go. The `delta`, `table`, `bars`, `checklist` and `source` parts are not in it. So say the figures that decide the matter in the `summary` or in each option's `detail`, and do not keep them for a part only.

If you write `context` yourself, begin it with the summary. A request whose `context` does not begin with it is refused when it is filed.

## Comments and replies

The owner can send words back without deciding. A comment and a question are one thing, and the request stays open. Whose turn it is comes from `Request.waiting`: a comment gives the turn to the team, and your reply gives it back. Reply in the same request, not in another one, and say what you changed (point 7).

## What not to do

- Do not put the decision in a part only. The options and `context` must stand without the explanation.
- Do not write a part that imitates the app (a signing prompt, a button, an error).
- Do not say the same sentence in `summary`, `about` and `context` and call it a background. Say what a stranger needs to know.
- Do not give a figure without its unit and its source.
- Do not ask for several things in one request. One request, one decision.

## Before you send

Read the request as the owner would, with no team and no history. Can you say, from this alone, what is asked, why now, what each option does, and what happens if nobody decides? If not, add that, not another part.
