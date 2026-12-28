"use strict";
const $ = id => document.getElementById(id);
const graph = $("graph"), reader = $("reader"), settings = $("settings"), menu = $("menu");
const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, n));
const value = id => Number($(id).value);
const notes = [...reader.querySelectorAll("article")].map(article => {
  const button = document.createElement("button");
  button.className = "node";
  button.dataset.id = article.id;
  button.append(document.createElement("span"));
  const name = article.querySelector("h1").textContent;
  button.firstChild.textContent = name;
  graph.append(button);
  const note = {
    id: article.id, name, article, button,
    pos: article.dataset.pos.split(" ").map(Number),
    links: article.dataset.links.split(" ").filter(Boolean)
  };
  button.onclick = event => { if (!event.detail) openNote(note); };
  // Opening the sidebar can move a different node under a stationary pointer.
  button.onpointermove = event => {
    if (event.pointerType === "mouse" && !pointers.size && !button.classList.contains("active")) highlight(note);
  };
  button.onpointerleave = () => {
    if (!pointers.size) highlight(nodes.find(n => n.button.matches(":focus-visible")));
  };
  button.onfocus = () => {
    if (!button.matches(":focus-visible")) return;
    const bounds = button.firstChild.getBoundingClientRect();
    if (bounds.left < 0 || bounds.right > frame.w || bounds.top < 42 || bounds.bottom > frame.h) {
      panX = -note.x * zoom;
      panY = -note.y * zoom;
      draw();
    }
    highlight(note);
  };
  // Hiding a removed note can fire blur before rebuild has laid out its replacement.
  button.onblur = () => { if (nodes.includes(note)) highlight(null); };
  return note;
});
let state = "base", current = null, root = null, origin = null;
let nodes = [], edges = [], zoom = 1, panX = 0, panY = 0;
const eligible = element => !element.dataset.states || element.dataset.states.split(" ").includes(state);
const available = note => eligible(note.article);
const adjacent = (a, b) => a.links.includes(b.id) || b.links.includes(a.id);
const neighbors = note => notes.filter(n => available(n) && adjacent(n, note));
const matches = (n, text) => n.name.toLowerCase().includes(text.toLowerCase().trim());

function highlight(selected) {
  if (!selected && nodes.includes(current)) selected = current;
  for (const n of nodes) {
    const near = selected && adjacent(n, selected);
    if (n === current) n.button.setAttribute("aria-current", "true");
    else n.button.removeAttribute("aria-current");
    n.button.classList.toggle("active", n === selected);
    n.button.classList.toggle("neighbor", !!near);
    n.button.classList.toggle("dim", !!selected && n !== selected && !near);
  }
  for (const {a, b, line} of edges) {
    const near = selected === a || selected === b;
    line.classList.toggle("active", near);
    line.classList.toggle("dim", !!selected && !near);
  }
  prioritizeLabels();
}

// Keep positions in full-canvas units. Opening a pane changes only the projection.
const frame = {spanX:1, spanY:1};
function draw(chooseSides = false) {
  if (graph.hidden) return;
  frame.w = graph.clientWidth;
  frame.h = graph.clientHeight;
  frame.sx = frame.w < innerWidth ? clamp((frame.w - 88) / frame.spanX, .15, 1) : 1;
  frame.sy = frame.h < innerHeight ? clamp((frame.h - 108) / frame.spanY, .15, 1) : 1;
  const scale = Math.sqrt(zoom);
  const radius = value("size") / 100 * scale;
  const stroke = 1.2 * value("thickness") / 100 * scale;
  const arrows = $("arrows").checked;
  const labels = clamp((zoom - value("fade") / 100) * 3, 0, 1);
  $("edges").style.setProperty("--stroke", stroke + "px");
  graph.style.setProperty("--labels", labels);
  graph.classList.toggle("faded", !labels);
  frame.radius = radius;
  frame.stroke = stroke;
  frame.arrows = arrows;
  project();
  placeLabels(chooseSides);
}

// Only project the moving geometry during a breath. Keep the chosen labels
// and their visibility stable until the view or the selection changes.
function project(time) {
  const {radius, stroke, arrows} = frame;
  for (const n of nodes) {
    n.cx = frame.w / 2 + (panX + (n.x + n.ox) * zoom) * frame.sx;
    n.cy = frame.h / 2 + (panY + (n.y + n.oy) * zoom) * frame.sy;
    n.r = (4.25 + 1.45 * n.degree) * radius + n.beat;
    n.button.style.setProperty("--diameter", n.r * 2 + "px");
    n.button.style.transform = "translate(" + (n.cx - 22) + "px," + (n.cy - 22) + "px)";
  }
  for (const {a, b, line, trace, pulse, delay} of edges) {
    const dx = b.cx - a.cx, dy = b.cy - a.cy;
    // Keep both rounded ends clear of the dots, even when a drag crosses a neighbor.
    const distance = Math.hypot(dx, dy);
    const start = a.r + 4 + stroke / 2, end = b.r + 4 + stroke / 2;
    const room = distance - start - end;
    line.style.display = trace.style.display = room > 0 ? "" : "none";
    if (room <= 0) {
      pulse.style.opacity = 0;
      continue;
    }
    const x1 = a.cx + dx * start / distance, y1 = a.cy + dy * start / distance;
    const x2 = b.cx - dx * end / distance, y2 = b.cy - dy * end / distance;
    line.setAttribute("x1", x1);
    line.setAttribute("y1", y1);
    line.setAttribute("x2", x2);
    line.setAttribute("y2", y2);
    trace.setAttribute("d", "M" + x1 + " " + y1 + "L" + x2 + " " + y2);
    line.setAttribute("marker-end", arrows && room > 7 ? "url(#arrow)" : "none");
    if (time !== undefined) {
      const progress = (time - delay + cycle) % cycle / transit;
      if (progress < 0 || progress >= 1) {
        pulse.style.opacity = 0;
        continue;
      }
      const ux = dx / distance, uy = dy / distance;
      const span = Math.min(94, room * .55);
      const forward = arrows || a.delay <= b.delay;
      const travel = progress * (room - span);
      const offset = forward ? travel : room - travel;
      const x = x1 + ux * offset, y = y1 + uy * offset;
      const length = forward ? span : -span;
      pulse.setAttribute("transform", "matrix(" + [ux*length, uy*length, -uy, ux, x, y].join(" ") + ")");
      const strength = line.classList.contains("dim") ? .12 : .72;
      pulse.style.opacity = strength * Math.min(1, time) * Math.sin(progress * Math.PI);
    }
  }
}

// Start in a repeatable arrangement, then relax links and separate nearby titles.
function layout() {
  resetSprings();
  const portrait = innerHeight > innerWidth;
  const w = Math.max(216, Math.min(innerWidth - 145, innerWidth * .79, 1150));
  const h = Math.max(180, Math.min(innerHeight - 145, innerHeight * .76, 850));
  const scale = Math.min(w, h * 1.25) / 4.4;
  const center = value("center") * .00025, repel = value("repel") * .00021;
  const pull = value("pull") * .00055, length = scale * value("distance") / 100;
  for (const n of nodes) {
    const [x, y] = n.pos;
    n.x = (portrait ? -y : x) * w / 200;
    n.y = (portrait ? x : y) * h / 200;
    n.width = n.button.firstChild.offsetWidth;
    n.height = n.button.firstChild.offsetHeight;
  }
  for (let step = 0; step < 36; step++) {
    for (const a of nodes) {
      a.x *= 1 - center;
      a.y *= 1 - center;
      for (const b of nodes) {
        if (a.id >= b.id) continue;
        const dx = a.x - b.x, dy = a.y - b.y, d = Math.hypot(dx, dy) || 1;
        let force = repel * (scale / Math.max(scale / 2, d)) ** 2;
        if (adjacent(a, b)) force -= pull * (d - length) / d;
        a.x += dx * force; b.x -= dx * force;
        a.y += dy * force; b.y -= dy * force;
      }
    }
  }
  // Center the settled bounds. Reserve space for the header and labels.
  if (!nodes.length) return;
  const xs = nodes.map(n => n.x), ys = nodes.map(n => n.y);
  const midX = (Math.min(...xs) + Math.max(...xs)) / 2;
  const midY = (Math.min(...ys) + Math.max(...ys)) / 2;
  const fitX = Math.min(portrait && nodes.length > 4 ? 1.2 : 1, w / (Math.max(...xs) - Math.min(...xs)));
  const fitY = Math.min(portrait && nodes.length > 4 ? 1.25 : 1, h / (Math.max(...ys) - Math.min(...ys)));
  const compact = innerHeight < 410 || innerWidth < 500;
  for (const n of nodes) {
    n.x = (n.x - midX) * (compact ? fitX : Math.min(fitX, fitY));
    n.y = (n.y - midY) * (compact ? fitY : Math.min(fitX, fitY)) + 6;
  }
  // Resolve title collisions independently of the forces, including narrow screens.
  for (let step = 0; step < 56; step++) {
    for (const a of nodes) {
      for (const b of nodes) {
        if (a.id >= b.id) continue;
        const dx = a.x - b.x, dy = a.y - b.y;
        const ox = (Math.max(44,a.width) + Math.max(44,b.width)) / 2 + 7 - Math.abs(dx);
        const oy = 61 - Math.abs(dy);
        if (ox <= 0 || oy <= 0) continue;
        if (ox < oy || (innerHeight < 410 && ox < 1.4 * oy)) {
          const shift = (Math.sign(dx) || 1) * ox / 2;
          a.x += shift; b.x -= shift;
        } else {
          const shift = (Math.sign(dy) || 1) * oy / 2;
          a.y += shift; b.y -= shift;
        }
      }
      if (innerWidth > 200) a.x = clamp(a.x, -innerWidth/2 + a.width/2 + 9, innerWidth/2 - a.width/2 - 9);
      a.y = clamp(a.y, -innerHeight/2 + 53, innerHeight/2 - 44);
    }
  }
  frame.spanX = 2 * Math.max(1, ...nodes.map(n => Math.abs(n.x)));
  frame.spanY = 2 * Math.max(1, ...nodes.map(n => Math.abs(n.y)));
  draw(true);
  waitForIdle();
}

function labelBox(n, [sx, sy]) {
  const w = n.width/2, h = n.height/2, gap = n.r + n.padding;
  // For an angled label, keep the end of the text directly over the dot.
  return {x:n.cx + sx * (w + (sy ? -6 : gap)), y:n.cy + sy * (h + gap), w, h};
}
function overlaps(a, b) {
  return Math.abs(a.x-b.x) < a.w+b.w+4 && Math.abs(a.y-b.y) < a.h+b.h+4;
}
function coversDot(n, box, reserve) {
  return nodes.some(b => {
    const r = Math.max(b.r, reserve);
    return b !== n && overlaps(box, {x:b.cx, y:b.cy, w:r, h:r});
  });
}
function crossesLink({x,y,w,h}) {
  // Test both projection axes of the label and the normal to the link.
  return edges.some(({a,b}) => {
    const vx = b.cx-a.cx, vy = b.cy-a.cy;
    return Math.abs(a.cx+b.cx-2*x) <= Math.abs(vx) + 2*w &&
      Math.abs(a.cy+b.cy-2*y) <= Math.abs(vy) + 2*h &&
      Math.abs(vx*(y-a.cy) - vy*(x-a.cx)) <= (w+3)*Math.abs(vy) + (h+3)*Math.abs(vx);
  });
}

// Choose a clear side once per layout. Never flip labels during pan, drag or zoom.
function placeLabels(chooseSides) {
  if (chooseSides) {
    const below = [0,1], sides = [below, [0,-1], [-1,0], [1,0], [-1,-1], [1,-1], [-1,1], [1,1]];
    for (const n of nodes) n.box = labelBox(n, below);
    for (const n of nodes) {
      let clear;
      n.side = sides.find(side => {
        const box = labelBox(n, side), {x,y,w,h} = box;
        if (x-w < 6 || x+w > frame.w-6 || y-h < 42 || y+h > frame.h-4) return false;
        if (coversDot(n, box, 0)) return false;
        clear ??= side;
        return !nodes.some(b => b !== n && overlaps(box, b.box)) &&
          !coversDot(n, box, 22) && !crossesLink(box);
      }) || clear || below;
      n.box = labelBox(n, n.side);
    }
  }
  for (const n of nodes) {
    if (!chooseSides) n.box = labelBox(n, n.side);
    n.button.style.setProperty("--dx", n.box.x - n.cx + "px");
    n.button.style.setProperty("--dy", n.box.y - n.cy + "px");
  }
  prioritizeLabels();
}

// Preserve the pointed or focused label first, then the best-connected notes.
function prioritizeLabels() {
  const shown = [];
  const active = nodes.find(n => n.button.classList.contains("active"));
  const priority = n => n === active ? Infinity : n.degree;
  for (const n of [...nodes].sort((a,b) => priority(b) - priority(a))) {
    const outside = n.box.x - n.box.w < 0 || n.box.x + n.box.w > frame.w ||
      n.box.y - n.box.h < 34 || n.box.y + n.box.h > frame.h;
    const crowded = (n !== active && shown.some(box => overlaps(n.box, box))) ||
      ((n !== active || n === current) && (coversDot(n, n.box, 0) || outside));
    n.button.classList.toggle("crowded", crowded);
    if (!crowded) shown.push(n.box);
  }
}

function rebuild() {
  for (const {line, trace, pulse} of edges) {line.remove(); trace.remove(); pulse.remove();}
  edges = [];
  nodes = notes.filter(available);
  if (root) {
    const visible = new Set([root]);
    for (let i = 0; i < value("depth"); i++) {
      for (const n of [...visible]) for (const other of neighbors(n)) visible.add(other);
    }
    nodes = nodes.filter(n => visible.has(n));
  }
  nodes = nodes.filter(n => matches(n, $("search").value));
  if (!$("orphans").checked) nodes = nodes.filter(n => nodes.some(b => adjacent(n, b)));
  for (const n of notes) {
    n.button.hidden = !nodes.includes(n);
    if (n.button.hidden) n.button.removeAttribute("aria-current");
  }
  for (const n of nodes) {
    const linked = nodes.filter(b => adjacent(n, b));
    n.degree = linked.length;
    n.button.classList.toggle("hub", n.degree >= 4);
    n.padding = n.degree >= 4 ? 9 : 6;
    n.button.setAttribute("aria-label", [n.name, ...linked.map(b => b.name)].join(", "));
    for (const other of nodes.filter(b => n.links.includes(b.id))) {
      const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
      const trace = document.createElementNS(line.namespaceURI, "path");
      trace.setAttribute("class", "trace");
      trace.setAttribute("pathLength", "1");
      const pulse = document.createElementNS(line.namespaceURI, "path");
      pulse.setAttribute("d", "M0 0H1");
      pulse.setAttribute("stroke", "url(#signal)");
      pulse.setAttribute("stroke-width", "2");
      pulse.style.opacity = 0;
      $("edges").append(line, trace, pulse);
      edges.push({a:n, b:other, line, trace, pulse});
    }
  }
  timePulses();
  $("empty").hidden = nodes.length > 0;
  layout();
  highlight(null);
}

function panel(open) {
  settings.hidden = !open;
  $("gear").setAttribute("aria-expanded", String(open));
  menu.hidden = true;
}
function home() {
  zoom = 1; panX = panY = 0;
}
const dock = $("dock"), index = $("index"), bar = $("bar");
let expanded = false, trail = [], cursor = -1, resized = false;
const reduce = matchMedia("(prefers-reduced-motion: reduce)");
let slideFrame = 0, reveal = 0;

// One progress value moves the pane, canvas boundary, nodes and links together.
// A new selection can reverse a close from its current position.
function slidePane(opening, done) {
  cancelAnimationFrame(slideFrame);
  const start = performance.now(), from = reveal, to = opening ? 1 : 0;
  const duration = matchMedia(reduce.media).matches ? 0 : (opening ? 320 : 235) * Math.abs(to - from);
  function step(now) {
    const t = reduce.matches || !duration ? 1 : clamp((now - start) / duration, 0, 1);
    const ease = opening ? 1 - (1-t) ** 3 : t*t*(3 - 2*t);
    reveal = from + (to - from) * ease;
    document.body.style.setProperty("--reveal", reveal);
    if (!expanded) draw(t === 1);
    if (t < 1) slideFrame = requestAnimationFrame(step);
    else {slideFrame = 0; done?.();}
  }
  step(start);
}

// A short highlight travels away from the selection, regardless of link direction.
function lightLinks(note) {
  const animate = note && !expanded && !matchMedia(reduce.media).matches;
  for (const {a,b,trace} of edges) {
    for (const animation of trace.getAnimations()) animation.cancel();
    if (!animate || (a !== note && b !== note)) continue;
    const outward = a === note;
    trace.animate([
      {strokeDashoffset: outward ? ".19" : "-1", opacity: 0},
      {opacity: .92, offset: .22},
      {opacity: .65, offset: .7},
      {strokeDashoffset: outward ? "-1" : ".19", opacity: 0}
    ], {duration: 455, easing:"cubic-bezier(.24,.52,.36,1)"});
  }
}
reduce.addEventListener("change", () => {if (reduce.matches) lightLinks(null);});

function showPane(browse = false) {
  clearTimeout(idleTimer);
  if (ambientFrame) runSprings();
  const opening = dock.hidden || dock.inert;
  dock.inert = false;
  panel(false);
  dock.hidden = false;
  bar.hidden = false;
  index.hidden = !browse;
  reader.hidden = browse;
  $("browse").hidden = true;
  $("browse").setAttribute("aria-expanded", "true");
  $("showList").setAttribute("aria-expanded", String(browse));
  $("showList").disabled = !current;
  $("previous").disabled = cursor <= 0;
  $("next").disabled = cursor >= trail.length - 1;
  $("expand").hidden = browse;
  const title = expanded ? "Restore split view" : "Expand note";
  $("expand").title = title;
  $("expand").setAttribute("aria-label", title);
  document.body.classList.toggle("split", !expanded);
  document.body.classList.toggle("expanded", expanded);
  document.querySelector("header").hidden = graph.hidden = expanded;
  if (expanded) {
    resetSprings();
    cancelAnimationFrame(slideFrame);
    slideFrame = 0;
    reveal = 1;
    document.body.style.removeProperty("--reveal");
  } else if (opening) slidePane(true);
  else if (resized) {layout(); resized = false;}
  else draw(true);
  highlight(null);
}
function overview() {
  cancelAnimationFrame(slideFrame);
  slideFrame = reveal = 0;
  document.body.style.removeProperty("--reveal");
  dock.inert = false;
  current = origin = null;
  trail = [];
  cursor = -1;
  expanded = false;
  dock.hidden = true;
  reader.hidden = true;
  index.hidden = true;
  $("list").replaceChildren();
  $("linked").replaceChildren();
  document.body.classList.remove("split", "expanded");
  document.querySelector("header").hidden = graph.hidden = false;
  $("browse").hidden = $("gear").hidden = false;
  $("browse").setAttribute("aria-expanded", "false");
  $("back").hidden = !root;
  $("depthRow").hidden = !root;
  $("location").textContent = root ? root.name : "";
}
function renderList() {
  const list = $("list");
  list.replaceChildren();
  const items = notes.filter(n => available(n) && matches(n, $("find").value));
  items.sort((a,b) => a.name.localeCompare(b.name));
  for (const n of items) {
    const row = document.createElement("button");
    row.textContent = n.name;
    row.dataset.note = n.id;
    if (n === current) row.setAttribute("aria-current", "true");
    row.onclick = () => openNote(n);
    list.append(row);
  }
  $("noNotes").hidden = !!items.length;
}
function browseNotes() {
  expanded = false;
  $("find").value = "";
  renderList();
  showPane(true);
  if (matchMedia("(pointer: fine)").matches) $("find").focus();
  else $("closePane").focus({preventScroll:true});
}
function toggleSize() {
  expanded = !expanded;
  showPane();
}
function closePane() {
  if (dock.inert) return;
  const target = origin?.button;
  dock.inert = true;
  current = null;
  trail = [];
  cursor = -1;
  lightLinks(null);
  highlight(null);
  slidePane(false, () => {
    overview();
    waitForIdle();
    if (resized) {layout(); resized = false;}
    else draw(true);
    if (target && !target.hidden) target.focus({preventScroll:true});
    else $("browse").focus({preventScroll:true});
  });
}
// Only the two internal links in the bundled handoffs are navigable.
// Preserve the verbatim text in the standalone file, including without JS.
for (const source of reader.querySelectorAll("article > pre")) {
  const content = document.createDocumentFragment();
  for (const line of source.textContent.split("\n")) {
    if (!line) continue;
    const heading = line.startsWith("## ");
    const row = document.createElement(heading ? "h2" : "div");
    const parts = (heading ? line.slice(3) : line).split(/\[([^\]]+)\]\((\.\.\/Projects\/studio\/count\.md|label\.md)\)/);
    row.append(parts[0]);
    for (let i = 1; i < parts.length; i += 3) {
      const link = document.createElement("button");
      link.className = "internal";
      link.dataset.open = parts[i+1] === "label.md" ? "water" : "count";
      link.textContent = parts[i];
      row.append(link, parts[i+2]);
    }
    content.append(row);
  }
  source.replaceWith(content);
}

function openNote(n, fromHistory = false) {
  if (!n || !available(n)) return;
  if (!current || graph.contains(document.activeElement) || !index.hidden) origin = n;
  if (!fromHistory && current !== n) {
    trail.splice(cursor + 1, trail.length, n);
    cursor++;
  }
  current = n;
  showPane();
  lightLinks(n);
  $("restriction").hidden = n.id === "hold" || n.id === "limit";
  for (const note of notes) note.article.hidden = note !== n;
  for (const e of n.article.querySelectorAll("[data-states]")) e.hidden = !eligible(e);
  for (const d of n.article.querySelectorAll("details")) d.open = false;
  $("linked").replaceChildren();
  for (const other of neighbors(n)) {
    const link = document.createElement("button");
    link.textContent = other.name;
    link.onclick = () => openNote(other);
    $("linked").append(link);
  }
  $("related").hidden = !$("linked").childElementCount;
  reader.scrollTop = 0;
  const heading = n.article.querySelector("h1");
  heading.tabIndex = -1;
  heading.focus({preventScroll:true});
}
function back() {
  if (expanded) toggleSize();
  else if (!index.hidden && current) {showPane(); $("showList").focus();}
  else if (!dock.hidden) closePane();
  else if (root) localGraph(null);
}
$("browse").onclick = browseNotes;
$("find").oninput = renderList;
$("find").onkeydown = event => {
  if (event.key === "Enter") $("list").firstElementChild?.click();
};
$("showList").onclick = () => index.hidden ? browseNotes() : showPane();
$("previous").onclick = () => openNote(trail[--cursor], true);
$("next").onclick = () => openNote(trail[++cursor], true);
$("expand").onclick = toggleSize;
$("closePane").onclick = closePane;
$("localNote").onclick = () => localGraph(current);
function simulate(next) {
  state = next;
  root = null;
  $("search").value = "";
  $("orphans").checked = true;
  home();
  overview();
  resized = false;
  rebuild();
  $("reset").hidden = state === "base";
  if (next !== "base") openNote(notes.find(n => n.id === ({
    corrected:"check", withdrawn:"manual", paused:"blocked", changed:"blocked", review:"blocked"
  })[next]));
}
function localGraph(n) {
  const target = n || root;
  root = n;
  panel(false);
  $("search").value = "";
  overview();
  home();
  rebuild();
  const focus = target && !target.button.hidden ? target.button : $("browse");
  focus.focus({preventScroll:true});
}
reader.onclick = event => {
  const item = event.target.closest("button");
  if (item?.dataset.set) simulate(item.dataset.set);
  if (item?.dataset.open) openNote(notes.find(n => n.id === item.dataset.open));
};
$("reset").onclick = () => simulate("base");
$("back").onclick = () => localGraph(null);

function colors() {
  const rules = [...$("groups").children].filter(row => row.firstChild.value.trim());
  for (const n of notes) {
    const group = rules.find(row => matches(n, row.firstChild.value));
    n.button.style.setProperty("--dot", group ? group.children[1].value : "");
  }
}
$("add").onclick = () => {
  const row = document.createElement("div");
  row.className = "row";
  const query = document.createElement("input"), color = document.createElement("input");
  const remove = document.createElement("button");
  query.type = "search";
  query.placeholder = "Search notes";
  query.setAttribute("aria-label", "Group search");
  color.type = "color";
  color.value = "#a88af9";
  color.setAttribute("aria-label", "Group color");
  remove.title = "Remove group";
  remove.textContent = "×";
  remove.onclick = () => {row.remove(); colors();};
  row.append(query, color, remove);
  $("groups").append(row);
  query.focus();
};
$("gear").onclick = () => panel(settings.hidden);
$("defaults").onclick = () => {
  for (const input of settings.querySelectorAll("input")) {
    input.value = input.defaultValue;
    input.checked = input.defaultChecked;
  }
  $("groups").replaceChildren();
  colors();
  home();
  rebuild();
};
$("fit").onclick = () => {home(); layout(); panel(false);};
settings.oninput = ({target}) => {
  if (target.closest("#groups")) colors();
  else if (["search","orphans","depth"].includes(target.id)) {home(); rebuild();}
  else if (["size","thickness","fade","arrows"].includes(target.id)) draw();
  else layout();
};

let menuNode;
function showMenu(node, x, y) {
  panel(false);
  menuNode = node;
  menu.hidden = false;
  menu.style.left = clamp(x, 5, innerWidth - menu.offsetWidth - 5) + "px";
  menu.style.top = clamp(y, 5, innerHeight - menu.offsetHeight - 5) + "px";
  $("openNote").focus();
}
$("openNote").onclick = () => openNote(menuNode);
$("local").onclick = () => localGraph(menuNode);
function nodeAt(target) {
  const button = target.closest(".node");
  return nodes.find(n => n.button === button);
}
graph.oncontextmenu = event => {
  const n = nodeAt(event.target);
  if (!n) return;
  event.preventDefault();
  cancelDrag();
  showMenu(n, event.clientX || n.cx, event.clientY || n.cy);
};
document.addEventListener("pointerdown", event => {
  if (!event.target.closest("#settings,#gear,#menu")) panel(false);
});

// Camera motion stays exact. Give the notes a little inertia relative to it,
// in screen pixels so a trackpad fling or a deep zoom can't throw them away.
function followView(dx, dy, scale = 1, x = 0, y = 0) {
  if (reduce.matches || document.hidden || (!dx && !dy && scale === 1)) return;
  for (const n of nodes) {
    if (n === drag?.node) continue;
    const weight = 2 + .5 * Math.min(6, n.degree);
    const vx = n.vx * zoom * frame.sx - weight * (dx + (n.cx + dx - x) * (scale - 1));
    const vy = n.vy * zoom * frame.sy - weight * (dy + (n.cy + dy - y) * (scale - 1));
    const limit = Math.max(1, Math.hypot(vx, vy) / (86 * weight));
    n.vx = vx / (limit * zoom * frame.sx);
    n.vy = vy / (limit * zoom * frame.sy);
  }
  runSprings();
}

function panBy(dx, dy) {
  panX += dx / frame.sx;
  panY += dy / frame.sy;
  followView(dx, dy);
  draw();
}

function magnify(scale, x, y, moveX = 0, moveY = 0) {
  const next = clamp(scale, .25, 5);
  const dx = (x - frame.w / 2) / frame.sx, dy = (y - frame.h / 2) / frame.sy;
  const ratio = next / zoom;
  panX = dx - (dx - panX - moveX / frame.sx) * ratio;
  panY = dy - (dy - panY - moveY / frame.sy) * ratio;
  zoom = next;
  followView(moveX, moveY, ratio, x, y);
  draw();
}
graph.addEventListener("wheel", event => {
  event.preventDefault();
  const delta = event.deltaY * (event.deltaMode === 1 ? 16 : 1);
  magnify(zoom * Math.exp(-delta * .0017), event.clientX, event.clientY);
}, {passive:false});
const pointers = new Map();
let drag;

// x/y are the settled layout. Springs move each node relative to that layout,
// so idle motion never accumulates and a thrown node returns to the drop point.
let springFrame = 0, lastFrame = 0, anchor = null;
let ambientFrame = 0, idleTimer = 0;
const cycle = 6.2, transit = 1.85;

// Start each connected component at its strongest hub. Stagger its branches,
// then pass the pulse on as it reaches the next note.
function timePulses() {
  for (const n of nodes) n.delay = undefined;
  for (const hub of [...nodes].sort((a,b) => b.degree - a.degree)) {
    if (hub.delay !== undefined) continue;
    hub.delay = 0;
    const queue = [hub];
    for (const n of queue) {
      let offset = 0;
      for (const b of nodes) {
        if (b.delay !== undefined || !adjacent(n, b)) continue;
        b.delay = n.delay + transit + offset;
        offset += .46;
        queue.push(b);
      }
    }
  }
  for (const edge of edges) {
    edge.delay = (Math.max(edge.a.delay, edge.b.delay) - transit + cycle) % cycle;
  }
}

function stopBreathing() {
  clearTimeout(idleTimer);
  if (!ambientFrame) return;
  cancelAnimationFrame(ambientFrame);
  ambientFrame = 0;
  for (const {pulse} of edges) pulse.style.opacity = 0;
}

function resetSprings() {
  stopBreathing();
  cancelAnimationFrame(springFrame);
  springFrame = 0;
  anchor = null;
  for (const n of nodes) n.ox = n.oy = n.vx = n.vy = n.beat = 0;
}

function waitForIdle() {
  clearTimeout(idleTimer);
  if (!nodes.length || graph.hidden || !dock.hidden || document.hidden || reduce.matches) return;
  idleTimer = setTimeout(() => {
    if (springFrame || ambientFrame) return;
    if (interacting()) {waitForIdle(); return;}
    const start = performance.now();
    let last = start;
    function breathe(now) {
      ambientFrame = requestAnimationFrame(breathe);
      if (now - last < 30) return;
      if (interacting()) {runSprings(); return;}
      const blend = 1 - Math.exp(-(now - last) / 90);
      last = now;
      const time = (now - start) / 1000;
      const phase = 2 * Math.PI / cycle;
      const ease = Math.min(1, time / 1.1);
      const breath = Math.sin(time * phase);
      const amplitude = ease * Math.min(1, zoom, frame.w / 720, frame.h / 500);
      for (const n of nodes) {
        const wave = Math.cos((time - n.delay) * phase);
        const distance = Math.max(90, Math.hypot(n.x, n.y));
        const lift = amplitude * (3.4 * breath + 1.3 * wave) / (distance * zoom);
        // Keep a hovered target still. Rejoin the wave gently on pointer leave.
        if (!n.button.matches(":hover")) {
          n.ox += (lift * n.x - n.ox) * blend;
          n.oy += (lift * n.y - n.oy) * blend;
        }
        n.beat = ease * Math.min(1, frame.radius) * (.26 * breath + .75 * Math.max(0, wave) ** 6);
      }
      project(time);
    }
    ambientFrame = requestAnimationFrame(breathe);
  }, 450);
}

function interacting() {
  return pointers.size || !settings.hidden || !menu.hidden || graph.querySelector(".node:focus-visible");
}

function runSprings() {
  stopBreathing();
  if (springFrame || graph.hidden || document.hidden || matchMedia(reduce.media).matches) return;
  lastFrame = performance.now();
  springFrame = requestAnimationFrame(integrate);
}

function integrate(now) {
  springFrame = 0;
  const elapsed = clamp(now - lastFrame, 0, 50);
  lastFrame = now;
  const held = drag?.node;
  const decay = Math.exp(-elapsed / 76);
  for (const n of nodes) n.beat *= decay;
  const tension = value("pull") * 1.55;
  // Substep long frames so a slow display can't turn damping into acceleration.
  const seconds = elapsed * .001;
  const steps = Math.max(1, Math.ceil(seconds * 120)), dt = seconds / steps;
  for (let i = 0; i < steps; i++) {
    for (const n of nodes) {
      n.ax = -155 * n.ox - 18 * n.vx;
      n.ay = -155 * n.oy - 18 * n.vy;
    }
    for (const {a,b} of edges) {
      const dx = (b === held ? drag.tx : b.ox) - (a === held ? drag.tx : a.ox);
      const dy = (b === held ? drag.ty : b.oy) - (a === held ? drag.ty : a.oy);
      const k = tension / Math.sqrt(Math.max(a.degree, b.degree));
      // The drop point is authoritative. Only the pointer can impart launch velocity.
      if (a !== anchor) {a.ax += k * dx; a.ay += k * dy;}
      if (b !== anchor) {b.ax -= k * dx; b.ay -= k * dy;}
    }
    for (const n of nodes) {
      if (n === held) continue;
      n.vx += n.ax * dt; n.vy += n.ay * dt;
      n.ox += n.vx * dt; n.oy += n.vy * dt;
    }
  }
  const moving = nodes.some(n => n !== held &&
    Math.hypot(n.vx, n.vy, n.ax / 16, n.ay / 16) * zoom > .65);
  if (moving) springFrame = requestAnimationFrame(integrate);
  else if (!held) {resetSprings(); waitForIdle();}
  if (!slideFrame) draw();
}

function unfold() {
  if (document.hidden || matchMedia(reduce.media).matches) return;
  for (const [i,n] of nodes.entries()) {
    const spread = .36 + .06 * Math.cos(i * 2.4);
    n.ox = -spread * n.x + .08 * n.y;
    n.oy = -spread * n.y - .08 * n.x;
  }
  draw();
  runSprings();
}

function onMotionChange() {
  resetSprings();
  if (!document.hidden) {draw(); waitForIdle();}
}
reduce.addEventListener("change", onMotionChange);
document.addEventListener("visibilitychange", onMotionChange);

function pinch() {
  const [a,b] = pointers.values();
  return {x:(a.x+b.x)/2, y:(a.y+b.y)/2, distance:Math.hypot(a.x-b.x, a.y-b.y)};
}
function cancelDrag() {
  if (drag?.node) runSprings();
  pointers.clear();
  drag = null;
  graph.classList.remove("drag");
  highlight(null);
}
graph.onpointerdown = event => {
  if (event.button !== 0) return;
  const x = event.clientX, y = event.clientY;
  graph.setPointerCapture(event.pointerId);
  pointers.set(event.pointerId,{x,y});
  if (pointers.size === 1) {
    drag = {node:nodeAt(event.target), x, y, moved:false, tx:0, ty:0, vx:0, vy:0, time:event.timeStamp};
    if (ambientFrame) runSprings();
    highlight(drag.node);
  } else {
    drag = {moved:true};
    runSprings();
  }
};
graph.onpointermove = event => {
  const prev = pointers.get(event.pointerId);
  if (!prev) return;
  const x = event.clientX, y = event.clientY;
  if (pointers.size >= 2) {
    const start = pinch();
    pointers.set(event.pointerId,{x,y});
    const end = pinch();
    magnify(zoom * end.distance / Math.max(start.distance, 1), end.x, end.y, end.x - start.x, end.y - start.y);
    return;
  }
  if (!drag.moved && Math.hypot(x - drag.x, y - drag.y) < 5) return;
  if (!drag.moved && drag.node) {
    const n = drag.node;
    anchor = n;
    n.x += n.ox; n.y += n.oy;
    n.ox = n.oy = n.vx = n.vy = 0;
  }
  drag.moved = true;
  graph.classList.add("drag");
  if (drag.node) {
    const dx = (x - prev.x) / (zoom * frame.sx), dy = (y - prev.y) / (zoom * frame.sy);
    drag.node.x += dx;
    drag.node.y += dy;
    // Saturate the tug on long drags and smooth recent pointer velocity.
    const limit = Math.max(1, Math.hypot(x - drag.x, y - drag.y) / 145);
    drag.tx = (x - drag.x) / (limit * zoom * frame.sx);
    drag.ty = (y - drag.y) / (limit * zoom * frame.sy);
    const dt = Math.max(8, event.timeStamp - drag.time) / 1000;
    const weight = 1 - Math.exp(-dt * 24);
    drag.vx += (dx / dt - drag.vx) * weight;
    drag.vy += (dy / dt - drag.vy) * weight;
    drag.time = event.timeStamp;
    runSprings();
    draw();
  } else panBy(x - prev.x, y - prev.y);
  pointers.set(event.pointerId,{x,y});
};
graph.onpointerup = event => {
  if (!pointers.delete(event.pointerId) || pointers.size) return;
  const selected = !drag.moved && drag.node;
  if (drag.moved && drag.node && !matchMedia(reduce.media).matches) {
    const speed = Math.hypot(drag.vx * frame.sx, drag.vy * frame.sy) * zoom;
    const gain = Math.exp(-(event.timeStamp - drag.time) / 38) / Math.max(1, speed / 330);
    drag.node.vx = drag.vx * gain;
    drag.node.vy = drag.vy * gain;
  }
  cancelDrag();
  if (selected) {origin = selected; openNote(selected);}
};
graph.onpointercancel = cancelDrag;
graph.onlostpointercapture = event => {if (pointers.has(event.pointerId)) cancelDrag();};
window.addEventListener("blur", cancelDrag);
document.addEventListener("keydown", event => {
  const key = event.key;
  if (key === "Escape") {
    event.preventDefault();
    if (!menu.hidden) {menu.hidden = true; menuNode.button.focus();}
    else if (!settings.hidden) {panel(false); $("gear").focus();}
    else back();
    return;
  }
  if (expanded || event.ctrlKey || event.metaKey || event.altKey || event.target.matches("input")) return;
  const direction = {ArrowUp:[0,1],ArrowDown:[0,-1],ArrowLeft:[1,0],ArrowRight:[-1,0]}[key];
  if (direction) {
    if (dock.contains(event.target)) return;
    const speed = event.shiftKey ? 100 : 30;
    panBy(direction[0] * speed, direction[1] * speed);
  } else if (["+", "=", "-"].includes(key)) {
    magnify(zoom * (key === "-" ? .8 : 1.25),frame.w/2,frame.h/2);
  } else if (key === "0") {home(); layout();}
  else if (key === "/") {
    panel(true);
    $("search").closest("details").open = true;
    $("search").focus();
  } else return;
  event.preventDefault();
});
window.addEventListener("resize", () => {
  menu.hidden = true;
  if (!expanded) layout(); else resized = true;
});
overview();
rebuild();
unfold();