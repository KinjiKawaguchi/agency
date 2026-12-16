//! `page_template` (agency#4589): a whole working request page for an agent to edit rather than write from nothing.
//! It keeps every rule of docs/request-page-guide.md: the colour tokens first in its style, the decision first, a
//! place per option, figures in a table that a script draws as a chart, tabs that only change what the page shows,
//! and the recommend message. It calls no node.
use super::page_check::place_of;
use super::request_page::tokens;
use agency_proto::org::is_hidden_char;
use serde::Deserialize;
use serde_json::{json, Value};

pub(super) const PAGE_TEMPLATE: &str = "page_template";

/// One option as the template takes it: the key and the line of the request's `options`.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct TemplateOption {
    pub key: String,
    pub text: String,
}

/// What `page_template` takes.
#[derive(Debug, Clone, Deserialize, Default)]
pub(super) struct Asked {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub options: Vec<TemplateOption>,
    #[serde(default)]
    pub recommend: Option<String>,
}

/// The tool, as `tools/list` gives it.
pub(super) fn tool() -> Value {
    json!({
        "name": PAGE_TEMPLATE,
        "description": "Get a whole working request page to edit, rather than writing one from nothing: the app's colour tokens first in its style, the decision on top, a named place for each option, the figures in a table that its script draws as a chart, tabs between the options that change only what the page shows, and the recommend message wired to the option you propose. Give it the request's title and options (the same keys and lines as ask_owner's options) and the key you propose; replace each placeholder in square brackets with what you know, keep the structure, and send it as explanation.page of ask_owner with the fallback it gives. It calls nothing.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "What is to be decided, as the request's title says it" },
                "options": {
                    "type": "array",
                    "description": "The request's options, as ask_owner takes them (key and text); two sample options when left out",
                    "items": {
                        "type": "object",
                        "properties": { "key": { "type": "string" }, "text": { "type": "string" } },
                        "required": ["key", "text"]
                    }
                },
                "recommend": { "type": "string", "description": "The key of the option you propose; the first when left out" }
            }
        }
    })
}

/// The answer of the tool: how to use the page, the page, and a fallback to complete.
pub(super) fn answer(asked: Asked) -> Value {
    let options = if asked.options.is_empty() {
        vec![
            TemplateOption {
                key: "keep".into(),
                text: "[Keep what we have]".into(),
            },
            TemplateOption {
                key: "change".into(),
                text: "[Change it]".into(),
            },
        ]
    } else {
        asked.options
    };
    let title = asked
        .title
        .unwrap_or_else(|| "[What is to be decided]".into());
    let recommended = asked
        .recommend
        .and_then(|key| options.iter().find(|option| option.key == key).cloned())
        .unwrap_or_else(|| options[0].clone());
    let html = page(&title, &options, &recommended);
    let fallback = format!(
        "{title}. I propose {}: [why, in one sentence]. [The two or three figures that decide it.] The page compares the options side by side ({}) with a chart of [what the figures are].",
        recommended.text,
        options.iter().map(|option| option.key.as_str()).collect::<Vec<_>>().join(", ")
    );
    let how = "Edit this page and send it as explanation.page of ask_owner, { \"html\": <the page>, \"fallback\": <its words> }. Replace every [placeholder] with what you know, put your figures in the table rows (the script draws the chart from them), and keep the token block, the places' ids and the recommend message. The second text is the page; the third is a fallback to complete.";
    json!({
        "content": [
            { "type": "text", "text": how },
            { "type": "text", "text": html },
            { "type": "text", "text": fallback }
        ],
        "isError": false
    })
}

/// The page for `options`, proposing `recommended`.
pub(super) fn page(
    title: &str,
    options: &[TemplateOption],
    recommended: &TemplateOption,
) -> String {
    let tabs: String = options
        .iter()
        .map(|option| {
            format!(
                "<button type=\"button\" role=\"tab\" data-place=\"{}\">What {} changes</button>",
                place_of(&option.key),
                text(&option.key)
            )
        })
        .collect();
    let sections: String = options.iter().map(option_section).collect();
    let rows: String = options
        .iter()
        .map(|option| {
            format!(
                "<tr><th scope=\"row\">{}</th><td>[0]</td></tr>",
                text(&option.key)
            )
        })
        .collect();
    let recommend = script_text(&recommended.key);
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
{tokens}
* {{ box-sizing: border-box; }}
body {{ margin: 0; padding: 16px; background: var(--panel); color: var(--ink); font: 15px/1.5 var(--font); }}
h1 {{ font-size: 18px; margin: 0 0 6px; }}
h2 {{ font-size: 15px; margin: 0 0 6px; }}
p {{ margin: 0 0 8px; color: var(--ink-2); }}
section {{ padding: 12px 0; border-top: 1px solid var(--border); }}
#decision {{ border-top: none; padding-top: 0; }}
.figures {{ display: flex; flex-wrap: wrap; gap: 8px; margin: 8px 0 0; }}
.figure {{ flex: 1 1 90px; background: var(--raised); border-radius: 12px; padding: 8px 10px; }}
.figure dt {{ font-size: 12px; color: var(--ink-3); }}
.figure dd {{ margin: 0; font: 600 18px/1.3 var(--mono); }}
.tabs {{ display: flex; flex-wrap: wrap; gap: 6px; padding: 12px 0 0; }}
.tabs button {{ font: inherit; font-size: 13px; padding: 4px 12px; border-radius: var(--radius-control); border: 1px solid var(--border-strong); background: var(--panel); color: var(--ink-2); cursor: pointer; }}
.tabs button[aria-selected="true"] {{ background: var(--accent); color: var(--on-accent); border-color: var(--accent); }}
.option.is-hidden {{ display: none; }}
.proposed {{ color: var(--ok); font-weight: 600; }}
table {{ border-collapse: collapse; width: 100%; font-variant-numeric: tabular-nums; }}
th, td {{ text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--border); }}
td {{ font-family: var(--mono); }}
svg text {{ fill: var(--ink-2); font: 12px var(--font); }}
</style>
</head>
<body>
<section id="decision">
<h1>{title}</h1>
<p>I propose <strong class="proposed">{proposed}</strong>: [why, in one sentence].</p>
<dl class="figures">
<div class="figure"><dt>[First figure that decides]</dt><dd>[0]</dd></div>
<div class="figure"><dt>[Second figure]</dt><dd>[0]</dd></div>
<div class="figure"><dt>[Third figure]</dt><dd>[0]</dd></div>
</dl>
</section>
<div class="tabs" role="tablist" hidden>{tabs}</div>
{sections}<section id="figures">
<h2>[What the figures are, and their unit]</h2>
<table id="figures-table">
<thead><tr><th scope="col">Option</th><th scope="col">[Unit]</th></tr></thead>
<tbody>{rows}</tbody>
</table>
<svg id="figures-chart" width="100%" height="0" role="img" aria-label="[What the chart shows]"></svg>
<p>Source: [where the figures come from].</p>
</section>
<section id="background">
<h2>Background</h2>
<p>[What a reader who knows nothing of your team needs: what it is about, why now, what happens if nobody decides.]</p>
</section>
<script>
(function () {{
  var tabs = document.querySelector('.tabs');
  var buttons = Array.prototype.slice.call(tabs.querySelectorAll('button'));
  var options = Array.prototype.slice.call(document.querySelectorAll('.option'));
  function show(place) {{
    options.forEach(function (option) {{ option.classList.toggle('is-hidden', option.id !== place); }});
    buttons.forEach(function (button) {{ button.setAttribute('aria-selected', String(button.dataset.place === place)); }});
  }}
  buttons.forEach(function (button) {{ button.addEventListener('click', function () {{ show(button.dataset.place); }}); }});
  tabs.hidden = false;
  show(buttons[0].dataset.place);

  var rows = Array.prototype.slice.call(document.querySelectorAll('#figures-table tbody tr'));
  var values = rows.map(function (row) {{ return parseFloat(row.cells[1].textContent.replace(/[^0-9.\-]/g, '')) || 0; }});
  var most = Math.max.apply(null, values.concat([1]));
  var chart = document.getElementById('figures-chart');
  var ns = 'http://www.w3.org/2000/svg';
  chart.setAttribute('height', String(rows.length * 28));
  chart.setAttribute('viewBox', '0 0 300 ' + rows.length * 28);
  rows.forEach(function (row, index) {{
    var bar = document.createElementNS(ns, 'rect');
    bar.setAttribute('x', '90');
    bar.setAttribute('y', String(index * 28 + 6));
    bar.setAttribute('height', '16');
    bar.setAttribute('rx', '3');
    bar.setAttribute('width', String(200 * values[index] / most));
    bar.style.fill = 'var(--series-' + (index % 8 + 1) + ')';
    var label = document.createElementNS(ns, 'text');
    label.setAttribute('x', '0');
    label.setAttribute('y', String(index * 28 + 19));
    label.textContent = row.cells[0].textContent;
    chart.appendChild(label);
    chart.appendChild(bar);
  }});

  parent.postMessage({{ agency: 'recommend', option: {recommend} }}, '*');
}})();
</script>
</body>
</html>
"#,
        title = text(title),
        proposed = text(&recommended.text),
        tokens = tokens(),
    )
}

fn option_section(option: &TemplateOption) -> String {
    format!(
        "<section class=\"option\" id=\"{}\">\n<h2>{}: {}</h2>\n<p>[What choosing it changes, with numbers: cost, time, people, scope.]</p>\n</section>\n",
        place_of(&option.key),
        text(&option.key),
        text(&option.text)
    )
}

/// `value` as text in HTML, with no character the page may not hold (a control or hidden character).
fn text(value: &str) -> String {
    value
        .chars()
        .filter(|c| !is_hidden_char(*c))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `value` as a string literal in a script: JSON, with `<` escaped so that the text never closes the script.
fn script_text(value: &str) -> String {
    let shown: String = value.chars().filter(|c| !is_hidden_char(*c)).collect();
    serde_json::to_string(&shown)
        .unwrap_or_else(|_| "\"\"".into())
        .replace('<', "\\u003c")
        .replace('\'', "\\u0027")
}
