// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use super::*;
use std::fmt::Write;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(super) fn text(page: &Edition) -> String {
    let mut out = format!(
        "{} · {} UTC\n{}\n",
        page.scope, page.generated_utc, page.notice
    );
    for (i, e) in page.entries.iter().enumerate() {
        writeln!(
            out,
            "\n{} UTC · {} · {} · {} · {}",
            e.recorded_utc, e.id, e.title, e.state, e.freshness
        )
        .unwrap();
        writeln!(
            out,
            "{} · {}",
            e.source,
            e.revision.as_deref().unwrap_or("no recorded digest")
        )
        .unwrap();
        for link in page.connections.iter().filter(|l| l.from == i) {
            writeln!(
                out,
                "  {} {} (line {})",
                link.relation,
                page.entries[link.to].id,
                link.line.unwrap_or_default()
            )
            .unwrap();
        }
        for point in &e.landmarks {
            writeln!(out, "  {} · line {}", point.kind, point.line).unwrap();
        }
        if let Some(body) = &e.body {
            writeln!(out, "{body}").unwrap();
        }
    }
    if let Some(n) = page.next_offset {
        writeln!(out, "\nMore records available with --offset {n}").unwrap();
    }
    out.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    out
}

// Only emit fragment links to generated IDs. Source Markdown stays inert text.
fn body_html(out: &mut String, e: &Entry, i: usize, body: &str) {
    let mut marked = e.landmarks.iter().peekable();
    out.push_str("<pre>");
    for (n, line) in body.lines().enumerate() {
        let number = n + 1;
        if marked.peek().is_some_and(|m| m.line == number) {
            let point = marked.next().unwrap();
            let class = if point.kind == "Review first" {
                "alert"
            } else {
                "focus"
            };
            writeln!(out,"<span id=\"p-{i}-{number}\" class=\"{class}\"><small>{} · Line {number}</small>{}</span>",point.kind,escape(line)).unwrap();
        } else if n == 0 && line.strip_prefix("# ") == Some(e.title.as_str()) {
            continue;
        } else if let Some(title) = line.strip_prefix("## ") {
            writeln!(out, "<strong>{}</strong>", escape(title)).unwrap();
        } else {
            writeln!(out, "{}", escape(line)).unwrap();
        }
    }
    out.push_str("</pre>");
}

pub(super) fn html(page: &Edition) -> String {
    let mut out = include_str!("head.html").to_owned();
    writeln!(
        out,
        "<header><p>OKHEMA &nbsp; / &nbsp; IKHNOS</p><h1>{}</h1><p>{} UTC</p><p>{}</p></header>",
        escape(&page.scope),
        escape(&page.generated_utc),
        escape(page.notice)
    )
    .unwrap();
    if let Some(n) = page.next_offset {
        writeln!(
            out,
            "<p>Earlier records are available. Use <code>--offset {n}</code>.</p>"
        )
        .unwrap();
    }
    let anchor = |i: usize| {
        format!(
            "<a href=\"#entry-{i}\">{}</a>",
            escape(&page.entries[i].title)
        )
    };
    for kind in ["Review first", "Match"] {
        let mut matches = page
            .entries
            .iter()
            .enumerate()
            .flat_map(|(i, e)| e.landmarks.iter().map(move |m| (i, m)))
            .filter(|(_, m)| m.kind == kind)
            .peekable();
        if matches.peek().is_some() {
            write!(out, "<aside><h2>{kind}</h2>").unwrap();
            let mut total = 0;
            for (i, m) in matches {
                if total < 12 {
                    writeln!(
                        out,
                        "<p><a href=\"#p-{i}-{}\">{}</a> · Line {}</p>",
                        m.line,
                        escape(&page.entries[i].title),
                        m.line
                    )
                    .unwrap();
                }
                total += 1;
            }
            if total > 12 {
                write!(out, "<p>{} more marked in the timeline</p>", total - 12).unwrap();
            }
            out.push_str("</aside>");
        }
    }
    if !page.connections.is_empty() {
        out.push_str("<nav id=\"connections\"><h2>Connections</h2><p>Follow either end of a connection to its source.</p>");
        for link in &page.connections {
            writeln!(
                out,
                "<div class=\"link\">{}<span>{}</span>{}</div>",
                anchor(link.from),
                link.relation,
                anchor(link.to)
            )
            .unwrap();
        }
        out.push_str("</nav>");
    }
    out.push_str("<main id=\"timeline\"><h2>Timeline</h2>");
    if page.entries.is_empty() {
        out.push_str("<p>No completed handoffs or selected notes on this page.</p>");
    }
    for (i, e) in page.entries.iter().enumerate() {
        let stamp = if let Some(author) = &e.owner {
            format!("{} · {}", escape(&e.state), escape(author))
        } else {
            "file modified".to_owned()
        };
        writeln!(out,"<article id=\"entry-{i}\"><p class=\"date\">{} UTC · {stamp} · {}</p><h3>{}</h3><code>{}</code>",escape(&e.recorded_utc),e.freshness,escape(&e.title),escape(&e.source)).unwrap();
        for link in page
            .connections
            .iter()
            .filter(|l| l.to == i && matches!(l.relation, "corrects" | "supersedes"))
        {
            writeln!(
                out,
                "<p class=\"warning\">{} {} this note. Read the change on line {}.</p>",
                anchor(link.from),
                link.relation,
                link.line.unwrap_or_default()
            )
            .unwrap();
        }
        for link in page.connections.iter().filter(|l| l.from == i) {
            writeln!(
                out,
                "<p>Line {} · {} {}</p>",
                link.line.unwrap_or_default(),
                link.relation,
                anchor(link.to)
            )
            .unwrap();
        }
        if let Some(body) = &e.body {
            body_html(&mut out, e, i, body);
        } else if e.freshness == "review_required" {
            writeln!(out,"<p class=\"warning\">A later note may change this decision. Review <code>okhema work show {}</code> before continuing.</p>",escape(&e.id)).unwrap();
        } else {
            out.push_str("<p class=\"warning\">No verified text available. Check the original before drawing conclusions.</p>");
        }
        out.push_str("<details><summary>Source and revisions</summary>");
        if let Some(digest) = &e.revision {
            writeln!(out, "<p>SHA-256</p><code>{}</code>", escape(digest)).unwrap();
        }
        for rev in &e.revisions {
            writeln!(
                out,
                "<p>{} UTC · {} · {}</p><code>{}</code>",
                escape(&rev.recorded_utc),
                escape(&rev.owner),
                escape(&rev.event),
                escape(&rev.digest)
            )
            .unwrap();
        }
        out.push_str("</details><footer><a href=\"#timeline\">Timeline ↑</a>");
        if !page.connections.is_empty() {
            out.push_str(" · <a href=\"#connections\">Connections ↑</a>");
        }
        out.push_str("</footer></article>");
    }
    out.push_str("</main></body></html>");
    out
}
