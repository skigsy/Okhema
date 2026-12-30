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
        for (status, line, _) in focus::rows(e) {
            writeln!(out, "  {status} · line {line}").unwrap();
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
fn title(e: &Entry) -> &str {
    if e.title.trim().is_empty() {
        &e.id
    } else {
        &e.title
    }
}

fn anchor(page: &Edition, i: usize) -> String {
    let entry = &page.entries[i];
    let title = title(entry);
    format!(
        "<a href=\"#entry-{i}\"><span class=\"serial\">{:02}</span> {}</a>",
        i + 1,
        escape(title)
    )
}

fn change(link: &ConnectionLink) -> bool {
    matches!(link.relation, "corrects" | "supersedes")
}

fn evidence(link: &ConnectionLink) -> String {
    match link.line {
        Some(line) => format!("<a href=\"#p-{}-{line}\">Line {line}</a>", link.from),
        None => format!("<a href=\"#entry-{}\">Source</a>", link.from),
    }
}

fn status(e: &Entry) -> &'static str {
    match e.freshness {
        "selected" => "Selected note",
        "current" => "Matches recorded digest",
        "review_required" => "Review required",
        "changed" => "Source changed",
        "unavailable" => "Source unavailable",
        _ => "Unverified source",
    }
}

#[derive(Default)]
struct Guide {
    review: String,
    decisions: String,
    matches: String,
}

// Bound the index, never the underlying text. Do not display a clipped decision
// that might leave a qualification or a withdrawal out of the sentence.
#[derive(Default)]
struct Excerpt<'a> {
    lines: Vec<(usize, &'a str)>,
    total: usize,
}
impl<'a> Excerpt<'a> {
    fn add(&mut self, n: usize, line: &'a str, limit: usize) {
        if self.total < limit {
            self.lines.push((n, line));
        }
        self.total += 1;
    }

    fn render(&self, out: &mut String, i: usize) {
        for &(n, line) in &self.lines {
            let quote = if line.chars().take(281).count() > 280 {
                "Read the full passage in context".to_owned()
            } else {
                escape(line.trim())
            };
            writeln!(out,"<a class=\"quote\" href=\"#p-{i}-{n}\"><span>{quote}</span><small>Line {n}</small></a>").unwrap();
        }
        if self.total > self.lines.len() {
            writeln!(
                out,
                "<a class=\"meta\" href=\"#entry-{i}\">{} more in this record</a>",
                self.total - self.lines.len()
            )
            .unwrap();
        }
    }
}

// Keep assertions attached to their source. A correction points backward, even
// when its recorded time precedes that of a later edit to the original file.
fn guide(page: &Edition) -> Guide {
    let mut guide = Guide::default();
    for (i, e) in page.entries.iter().enumerate() {
        let Some(body) = &e.body else {
            writeln!(
                guide.review,
                "<div class=\"extract\">{} · {}. Text withheld.</div>",
                anchor(page, i),
                status(e)
            )
            .unwrap();
            continue;
        };
        let mut review = Excerpt::default();
        let mut focus = Excerpt::default();
        let mut marked = Excerpt::default();
        let mut decision = false;
        let mut fenced = false;
        let mut points = e.landmarks.iter().peekable();
        for (n, line) in body.lines().enumerate() {
            let Some(point) = points.peek() else { break };
            let trimmed = line.trim();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
            }
            if n + 1 != point.line {
                continue;
            }
            let kind = point.kind;
            let _ = points.next();
            match kind {
                "Review first" => review.add(n + 1, line, 3),
                "Match" => focus.add(n + 1, line, 2),
                "Context" | "Effective date" if !fenced => {
                    let Some((label, value)) = trimmed.trim_start_matches("- ").split_once(':')
                    else {
                        continue;
                    };
                    if value.trim().is_empty() {
                        continue;
                    }
                    if matches!(label, "Decision" | "Correction") {
                        decision = true;
                    } else if !matches!(label, "Reason" | "Effective" | "Applied") {
                        continue;
                    }
                    marked.add(n + 1, line, 5);
                }
                _ => {}
            }
        }
        let changes = page
            .connections
            .iter()
            .filter(|l| change(l) && (l.from == i || l.to == i))
            .collect::<Vec<_>>();
        let revises = changes.iter().any(|l| l.from == i);
        let heading = || {
            format!(
                "<div class=\"extract\"><div class=\"source\">{}<time>{} UTC</time></div>",
                anchor(page, i),
                escape(&e.recorded_utc)
            )
        };
        for (section, group) in [(&mut guide.review, &review), (&mut guide.matches, &focus)] {
            if group.total > 0 {
                section.push_str(&heading());
                group.render(section, i);
                section.push_str("</div>");
            }
        }
        if !decision && !revises {
            continue;
        }
        let out = &mut guide.decisions;
        out.push_str(&heading());
        if let Some((n, _)) = review.lines.first() {
            writeln!(out,"<p class=\"row\"><a class=\"history\" href=\"#p-{i}-{n}\">Review first · Line {n}</a></p>").unwrap();
        }
        for l in changes {
            let relation = escape(l.relation);
            if l.to == i {
                writeln!(
                    out,
                    "<p class=\"row history\">{} {relation} this record · {}</p>",
                    anchor(page, l.from),
                    evidence(l)
                )
                .unwrap();
            } else {
                writeln!(
                    out,
                    "<p class=\"row history\">This record {relation} {} · {}</p>",
                    anchor(page, l.to),
                    evidence(l)
                )
                .unwrap();
            }
        }
        marked.render(out, i);
        out.push_str("</div>");
    }
    guide
}

fn navigation(out: &mut String, page: &Edition) {
    out.push_str("<aside class=\"rail\" aria-label=\"Project navigation\" tabindex=\"0\">");
    if !page.connections.is_empty() {
        out.push_str("<nav id=\"connections\" aria-labelledby=\"connection-title\"><h2 id=\"connection-title\">Connections</h2><p class=\"hint\">Follow a line to the exact wording.</p><ol>");
        for i in 0..page.entries.len() {
            let mut links = page.connections.iter().filter(|l| l.from == i).peekable();
            if links.peek().is_none() {
                continue;
            }
            write!(out, "<li>{}", anchor(page, i)).unwrap();
            for l in links {
                let color = if change(l) { "history" } else { "" };
                writeln!(
                    out,
                    "<div class=\"branch\"><div class=\"edge {color}\">{} · {}</div>{}</div>",
                    escape(l.relation),
                    evidence(l),
                    anchor(page, l.to)
                )
                .unwrap();
            }
            out.push_str("</li>");
        }
        out.push_str("</ol></nav>");
    }
    out.push_str("<nav class=\"index\" id=\"index\" aria-labelledby=\"index-title\"><h2 id=\"index-title\">Record index</h2><ol>");
    for (i, e) in page.entries.iter().enumerate() {
        writeln!(
            out,
            "<li>{}<time>{} UTC</time></li>",
            anchor(page, i),
            escape(&e.recorded_utc)
        )
        .unwrap();
    }
    out.push_str("</ol></nav></aside>");
}

fn body_html(out: &mut String, page: &Edition, i: usize, body: &str) {
    let e = &page.entries[i];
    let mut marked = e.landmarks.iter().peekable();
    let mut links = BTreeMap::new();
    for link in page.connections.iter().filter(|l| l.from == i) {
        if let Some(n) = link.line {
            links.insert(n, if change(link) { "Change" } else { "Connection" });
        }
    }
    for (status, line, _) in focus::rows(e) {
        links.entry(line).or_insert(status);
    }
    out.push_str("<pre>");
    for (n, line) in body.lines().enumerate() {
        let number = n + 1;
        let kind = if marked.peek().is_some_and(|m| m.line == number) {
            marked.next().map(|p| p.kind)
        } else {
            links.get(&number).copied()
        };
        if let Some(label) = kind {
            let class = match label {
                "Review first" => "alert",
                "Change" => "change",
                _ => "focus",
            };
            writeln!(out,"<span id=\"p-{i}-{number}\" class=\"{class}\"><small>{} · Line {number}</small>{}</span>",escape(label),escape(line)).unwrap();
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

fn entry_html(out: &mut String, page: &Edition, i: usize) {
    let e = &page.entries[i];
    let touched = page.connections.iter().any(|l| l.to == i && change(l));
    let class = if touched || e.body.is_none() {
        "changed"
    } else {
        ""
    };
    let stamp = if let Some(author) = &e.owner {
        format!("Ledger event · {} · {}", escape(&e.state), escape(author))
    } else {
        "File modified".to_owned()
    };
    writeln!(out,"<article id=\"entry-{i}\" class=\"{class}\" data-freshness=\"{}\"><div class=\"byline\"><span class=\"serial\">{:02}</span><time>{} UTC</time><span>{}</span></div><h3>{}</h3><p class=\"meta\">{stamp}</p><code>{}</code>",escape(e.freshness),i+1,escape(&e.recorded_utc),status(e),escape(title(e)),escape(&e.source)).unwrap();
    for link in page.connections.iter().filter(|l| l.to == i || l.from == i) {
        let relation = escape(link.relation);
        let class = if change(link) { "warning" } else { "reference" };
        let line = evidence(link);
        if link.to == i {
            writeln!(
                out,
                "<div class=\"{class}\">{} {relation} this record · {line}</div>",
                anchor(page, link.from)
            )
            .unwrap();
        } else {
            writeln!(
                out,
                "<div class=\"{class}\">{line} · This record {relation} {}</div>",
                anchor(page, link.to)
            )
            .unwrap();
        }
    }
    if let Some(body) = &e.body {
        body_html(out, page, i, body);
    } else if e.freshness == "review_required" {
        writeln!(out,"<p class=\"warning\">A later note may change this decision. Review <code>okhema work show {}</code> before continuing.</p>",escape(&e.id)).unwrap();
    } else {
        out.push_str("<p class=\"warning\">No verified text available. Check the original before drawing conclusions.</p>");
    }
    writeln!(out,"<details><summary>Source and revisions</summary><p>Record <code>{}</code></p><p>Source <code>{}</code></p>",escape(&e.id),escape(&e.source)).unwrap();
    if let Some(digest) = &e.revision {
        let label = if e.owner.is_some() {
            "Recorded SHA-256"
        } else {
            "Selected file SHA-256"
        };
        writeln!(out, "<p>{label}</p><code>{}</code>", escape(digest)).unwrap();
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
    out.push_str(
        "</details><footer><a href=\"#timeline\">Timeline ↑</a><a href=\"#index\">Index ↑</a>",
    );
    if !page.connections.is_empty() {
        out.push_str("<a href=\"#connections\">Connections ↑</a>");
    }
    out.push_str("<a href=\"#top\">Top ↑</a></footer></article>");
}

pub(super) fn html(page: &Edition) -> String {
    let mut out = include_str!("head.html").to_owned();
    let guide = guide(page);
    let count = page.entries.len();
    writeln!(out,"<header id=\"top\" class=\"mast\"><div class=\"imprint\"><div class=\"brand\">Okhema &nbsp; / &nbsp; Ikhnos</div><time>Generated {} UTC</time></div><h1>{}</h1><p>{}</p>",escape(&page.generated_utc),escape(&page.scope),escape(page.notice)).unwrap();
    if let Some(n) = page.next_offset {
        writeln!(
            out,
            "<p>Earlier records are available. Use <code>--offset {n}</code>.</p>"
        )
        .unwrap();
    }
    let mut direction = String::new();
    for (i, entry) in page.entries.iter().enumerate() {
        for (status, line, row) in focus::rows(entry) {
            let text = escape(row["text"].as_str().unwrap_or_default());
            writeln!(direction, r##"<div class="row"><a href="#p-{i}-{line}">{status} · {} · Line {line}</a><p class="quote">{text}</p></div>"##,escape(title(entry))).unwrap();
        }
    }
    let sections = [
        ("review", "Review first", &guide.review, ""),
        (
            "direction",
            "Priorities and follow-ups",
            &direction,
            "Read each source separately. A possible follow-up is a lead to check, never a task assignment.",
        ),
        (
            "decisions",
            "Decisions and changes",
            &guide.decisions,
            "Check the stated dates and exceptions in each source. The most recent edit alone cannot establish which decision applies.",
        ),
        ("matches", "Matches", &guide.matches, ""),
    ];
    if count > 0 {
        out.push_str("<nav class=\"jump\" aria-label=\"Jump to section\">");
        for (id, title, section, _) in sections {
            if !section.is_empty() {
                write!(out, "<a href=\"#{id}\">{title}</a>").unwrap();
            }
        }
        if !page.connections.is_empty() {
            write!(
                out,
                "<a href=\"#connections\">Connections <small>{}</small></a>",
                page.connections.len()
            )
            .unwrap();
        }
        write!(
            out,
            "<a href=\"#timeline\">Timeline <small>{count}</small></a></nav>"
        )
        .unwrap();
    }
    out.push_str("</header><main class=\"layout\"><div class=\"lead\">");
    for (id, title, section, hint) in sections {
        if section.is_empty() {
            continue;
        }
        write!(out, "<section id=\"{id}\"><h2>{title}</h2>").unwrap();
        if !hint.is_empty() {
            write!(out, "<p class=\"hint\">{hint}</p>").unwrap();
        }
        out.push_str(section);
        out.push_str("</section>");
    }
    out.push_str("</div>");
    if count > 0 {
        navigation(&mut out, page);
    }
    out.push_str("<section id=\"timeline\"><div class=\"timeline-intro\"><h2>Timeline</h2>");
    if count == 0 {
        out.push_str(
            "<p class=\"empty\">No completed handoffs or selected notes on this page.</p>",
        );
    } else {
        out.push_str("<p class=\"hint\">Newest records first. Times show file edits or ledger events. Effective dates appear in the original text.</p>");
    }
    out.push_str("</div>");
    for i in 0..count {
        entry_html(&mut out, page, i);
    }
    out.push_str("</section></main></body></html>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(sources: &[(&str, Option<&str>)]) -> Edition {
        let mut page = Edition {
            scope: "Projects/Tide & Stone".into(),
            generated_utc: "2026-06-08 12:34:56".into(),
            notice: NOTICE,
            entries: Vec::new(),
            next_offset: None,
            connections: Vec::new(),
        };
        for &(id, source) in sources {
            let mut e = Entry {
                id: id.into(),
                title: format!("Reading <{id}>"),
                source: format!("Projects/Tide & Stone/{id}.md"),
                recorded_utc: page.generated_utc.clone(),
                state: "note".into(),
                freshness: if source.is_some() {
                    "selected"
                } else {
                    "review_required"
                },
                owner: None,
                revision: None,
                revisions: Vec::new(),
                body: source.map(str::to_owned),
                landmarks: Vec::new(),
                direction: None,
            };
            mark(&mut e, Some("change"));
            page.entries.push(e);
        }
        connect_entries(&mut page);
        page
    }

    #[test]
    fn links_go_to_the_original_lines_even_with_overlapping_markers() {
        let page = copy(&[
            (
                "A",
                Some(
                    "Decision: Keep both.\nReason: No change in cost.\nEffective: May\nCorrects: [change](B.md)\nHold: Read both.",
                ),
            ),
            (
                "B",
                Some("Decision: Keep one.\nSource: A.md\n[External](https://example.invalid)"),
            ),
        ]);
        let output = html(&page);
        assert!(output.contains("Reading &lt;A&gt;"));
        assert!(output.contains("href=\"#p-0-4\""));
        assert!(output.contains("href=\"#p-1-2\""));
        assert!(output.find("id=\"review\"").unwrap() < output.find("id=\"decisions\"").unwrap());
        assert!(output.contains("corrects this record"));
        for part in output.split("href=\"").skip(1) {
            let fragment = part.split('"').next().unwrap().strip_prefix('#').unwrap();
            assert_eq!(output.matches(&format!(" id=\"{fragment}\"")).count(), 1);
        }
    }

    #[test]
    fn withheld_bodies_and_example_decisions_do_not_feed_the_summary() {
        let page = copy(&[
            ("old", None),
            (
                "note",
                Some(
                    "~~~\nDecision: Example only.\n~~~\nProposal: Consider this.\nSource: old.md\n<script>no()</script>",
                ),
            ),
        ]);
        let output = html(&page);
        assert!(!output.contains("id=\"decisions\"") && !output.contains("id=\"connections\""));
        assert!(output.contains("Text withheld.") && output.contains("okhema work show old"));
        assert!(!output.contains("<script>"));
        assert!(output.contains("&lt;script&gt;no()&lt;/script&gt;"));
        assert_eq!(output.matches("Example only.").count(), 1);
        assert!(!html(&copy(&[])).contains("href=\""));
    }
}
