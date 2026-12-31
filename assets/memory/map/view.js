// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT
(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  const main = document.querySelector('main');
  const {nodes, edges, generated, sources, next_offset} = JSON.parse($('data').textContent);
  const byId = new Map(nodes.map(n => [n.id,n]));
  const pins = new Set(), visits = [];
  const narrow = matchMedia('(max-width:1100px)');
  const mobile = matchMedia('(max-width:800px)');
  const theme = matchMedia('(prefers-color-scheme:dark)');
  const plain = word => (word || '').replace(/[-_]+/g,' ');
  const alpha = (a,b) => a.title.localeCompare(b.title);
  const recent = (a,b) => (b.date || '').localeCompare(a.date || '') || alpha(a,b);
  const isProject = n => n.kind === 'project';
  const isPattern = n => n.kind === 'pattern';
  const headline = n => n.comparison === 'contrast' ? 'Different choices' :
    n.comparison === 'recurring_subject' ? 'Shared subject' : isPattern(n) ? 'Possible pattern' : plain(n.kind);
  const isDecision = n => isPattern(n) || n.direction || n.insight || n.status === 'Review first';
  const section = n => n.status === 'Review first' ? 0 : n.status === 'Current in this source' ? 1 :
    n.status === 'Possible follow-up' ? 2 : isPattern(n) ? 3 : n.status === 'Earlier in this source' ? 5 : 4;
  const writtenDate = n => n.direction?.date || n.insight?.date || n.date;
  const code = n => n.project || (isProject(n) ? n.id.slice(8) : '');
  const join = (...values) => values.filter(Boolean).join(' · ');
  const format = (date, options = {year:'numeric',month:'short',day:'numeric'}) =>
    date ? new Date(date.slice(0,10) + 'T12:00:00').toLocaleDateString('en-US',options) : '';
  const projects = nodes.filter(isProject);
  // Prefer the project name on the canvas. Keep the exact path searchable.
  const names = new Map();
  for (const p of projects) {
    const name = p.title.split(/[\\/]/).pop();
    names.set(name,(names.get(name)||0)+1);
  }
  for (const p of projects) {
    const name = p.title.split(/[\\/]/).pop();
    p.source = p.title;
    if (name && names.get(name) === 1) p.title = name;
  }
  projects.sort(alpha);
  const projectNames = new Map(projects.map(p => [code(p),p.title]));
  const projectName = p => projectNames.get(p) || p;
  let current, mode = 'browse', cursor = -1, page = 0, size = 0;
  let zoom = 1, x = 0, y = 0, drag = null;

  function el(tag, className, text) {
    const e = document.createElement(tag);
    if (className) e.className = className;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  function jumpButton(n, style) {
    const b = el('button',style);
    b.dataset.kind = n.kind;
    b.dataset.node = n.id;
    b.title = n.title;
    b.onclick = event => {
      visit(n);
      if (!event.detail) $('detail').focus({preventScroll:!mobile.matches});
    };
    return b;
  }
  function setTheme(dark) {
    document.documentElement.classList.toggle('dark',dark);
    $('theme').title = dark ? 'Use light theme' : 'Use dark theme';
    $('theme').setAttribute('aria-label',$('theme').title);
  }
  setTheme(theme.matches);
  $('theme').onclick = () => setTheme(!document.documentElement.classList.contains('dark'));
  if (!nodes.length) {
    $('detail').append(el('h1','','No records in this snapshot'));
    return;
  }

  // Index each relationship in both directions, retaining the original direction and evidence.
  for (const n of nodes) {
    n.links = new Map();
    n.scope = new Set([code(n)].filter(Boolean));
  }
  function connect(a,b,edge) {
    if (!a.links.has(b)) a.links.set(b,[]);
    a.links.get(b).push(edge);
    if (code(b)) a.scope.add(code(b));
  }
  for (const edge of edges) {
    const a = byId.get(edge.from), b = byId.get(edge.to);
    if (a && b && a !== b) {
      connect(a,b,edge);
      connect(b,a,edge);
    }
  }
  for (const n of nodes) {
    const notes = [...n.links.values()].flat().map(e => join(plain(e.kind), e.why));
    const context = n.insight?.links?.map(l => join(l.relation,l.text)) || [];
    n.searchable = [n.title,n.text,n.date,n.status,n.id,n.kind,n.source,...n.scope,
      n.insight?.heading,n.insight?.date,n.insight?.text,...context,
      ...Array.from(n.scope,projectName),...notes].join(' ').toLowerCase();
    n.neighbors = [...n.links.keys()].sort((a,b) =>
      Number(b.scope.size > 1) - Number(a.scope.size > 1) || recent(a,b));
    // Lead with a mix of decisions, ideas and related projects even in a large workspace.
    if (isProject(n)) {
      const byType = new Map();
      for (const other of n.neighbors) {
        if (!byType.has(other.kind)) byType.set(other.kind, []);
        byType.get(other.kind).push(other);
      }
      const layered = [];
      const kinds = [...new Set(['decision','project','goal','preference','idea','observation',...byType.keys()])];
      while (layered.length < n.neighbors.length) {
        for (const k of kinds) if (byType.get(k)?.length) layered.push(byType.get(k).shift());
      }
      n.neighbors = layered;
    }
  }

  for (const n of projects) $('project').add(new Option(n.title,code(n)));
  for (const kind of [...new Set(nodes.map(n => n.kind))].sort()) {
    $('kind').add(new Option(kind[0].toUpperCase()+plain(kind.slice(1)),kind));
  }
  $('snapshot').textContent = join('Offline snapshot',format(generated),Object.keys(next_offset || {}).length && 'More history available via --offset');
  const initial = nodes.find(isProject) || nodes[0];

  function list() {
    const query = $('search').value.trim().toLowerCase();
    const words = query.split(/\s+/);
    const kind = $('kind').value, project = $('project').value, across = $('across').checked;
    const rows = nodes.filter(n =>
      (mode !== 'pinned' || pins.has(n)) && (mode !== 'timeline' || n.date) &&
      (mode !== 'decisions' || isDecision(n)) &&
      (!kind || kind === n.kind) && (!project || n.scope.has(project)) &&
      (!across || n.scope.size > 1) && words.every(w => n.searchable.includes(w)));
    const rank = n => Number(n.title.toLowerCase().includes(query)) +
      (project && code(n) === project ? (isProject(n) ? 4 : 2) : 0);
    rows.sort((a,b) => mode === 'decisions' ?
      section(a) - section(b) ||
      writtenDate(b).localeCompare(writtenDate(a)) || (b.line||0)-(a.line||0) || alpha(a,b) :
      mode === 'timeline' ? recent(a,b) :
      rank(b)-rank(a) || (across && b.scope.size-a.scope.size) ||
      Number(isProject(b))-Number(isProject(a)) || (isProject(a) ? alpha(a,b) : recent(a,b)));
    $('pinned').title = pins.size + ' pinned this session';
    $('clear').hidden = !(kind || project || across || query || mode !== 'browse');
    $('counts').textContent = rows.length + (rows.length === 1 ? ' result' : ' results') +
      (mode === 'pinned' ? ' · This session' : '');
    const frag = document.createDocumentFragment();
    if (!rows.length) frag.append(el('p','',mode === 'pinned' && !pins.size ?
      'Use ☆ Pin on a record to save it here for this session.' : 'No matches. Try another word or reset the filters.'));
    let previous = '';
    for (const n of rows) {
      const group = mode === 'timeline' ? format(n.date,{month:'long',year:'numeric'}) :
        mode === 'decisions' ? ['Review first','Current in each source','Possible follow-ups',
          'Across notes','Choices and context','Earlier in each source'][section(n)] :
        (!query && !across && !kind && mode === 'browse') ? (isProject(n) ? 'Projects' : 'Records') : '';
      if (group && previous !== group) frag.append(el('div','group',group));
      previous = group;
      const item = jumpButton(n,'item');
      if (n === current) item.setAttribute('aria-current','true');
      const summary = el('div');
      const label = isPattern(n) ? join('Unconfirmed',Array.from(n.scope,projectName).join(', ')) :
        across ? Array.from(n.scope,projectName).join(', ') :
        join(isProject(n) ? '' : plain(n.kind), !isProject(n) && projectName(code(n)), format(mode === 'decisions' ? writtenDate(n) : n.date),
          isProject(n) && (n.links.size + (n.links.size === 1 ? ' connection' : ' connections')));
      summary.append(el('span','',(pins.has(n) ? '★ ' : '') + n.title),el('small','',label));
      item.title = join(n.title,label);
      item.append(el('i','dot'),summary);
      frag.append(item);
    }
    $('results').replaceChildren(frag);
    $('results').scrollTop = 0;
    const matches = $('results').querySelectorAll('.item');
    matches.forEach((item,i) => { item.tabIndex = i ? -1 : 0; });
  }
  const session = crypto.randomUUID();
  const state = () => ({map:session, cursor, mode});
  function changeMode(next) {
    mode = next;
    if (current) history.replaceState(state(),'');
    for (const button of $('modes').children) button.setAttribute('aria-pressed',button.id === next);
    list();
  }
  for (const button of $('modes').children) button.onclick = () => changeMode(button.id);
  for (const id of ['search','kind','project','across']) $(id).oninput = list;
  $('clear').onclick = () => {
    $('search').value = $('project').value = $('kind').value = '';
    $('across').checked = false;
    changeMode('browse');
  };
  function drawer(open) {
    main.classList.toggle('show',open && narrow.matches);
    $('open').setAttribute('aria-expanded',main.classList.contains('show'));
    $('open').textContent = main.classList.contains('show') ? 'Close' : 'Browse';
    if (open) {
      if (mobile.matches) window.scrollTo(0,0);
      $('search').focus();
      $('search').select();
    }
  }
  $('open').onclick = () => drawer(!main.classList.contains('show'));
  narrow.onchange = () => drawer(false);
  document.addEventListener('click',e => {
    if (!e.target.closest('#open,#library')) drawer(false);
  });

  function showPin() {
    $('pin').setAttribute('aria-pressed',pins.has(current));
    $('pin').textContent = pins.has(current) ? '★ Pinned' : '☆ Pin';
    $('pin').title = pins.has(current) ? 'Unpin (P)' : 'Pin this selection (P)';
  }
  $('pin').onclick = () => {
    if (pins.has(current)) pins.delete(current);
    else pins.add(current);
    showPin();
    const scroll = $('results').scrollTop;
    list();
    $('results').scrollTop = scroll;
  };

  // All source text is inert. The reader never follows a path or URL in a note.
  const picker = $('documents'), modal = $('source-reader');
  sources.forEach((s,i) => {
    if (s?.body != null) picker.add(new Option(s.source,i));
  });
  $('show-source').disabled = !picker.options.length;
  function read(index,line) {
    if (sources[index]?.body == null) index = Number(picker.value);
    const record = sources[index];
    if (record?.body == null) return;
    picker.value = String(index);
    $('revision').textContent = join(record.source, line && 'Line '+line, record.revision && 'SHA-256 '+record.revision);
    const pre = $('source-body');
    pre.replaceChildren();
    if (!modal.open) modal.showModal();
    if (line > 0) {
      let start = 0;
      for (let i=1; i<line; i++) {
        const next = record.body.indexOf('\n',start);
        if (next === -1) break;
        start = next+1;
      }
      const end = record.body.indexOf('\n',start);
      const stop = end === -1 ? record.body.length : end;
      const mark = el('mark','',record.body.slice(start,stop));
      pre.append(record.body.slice(0,start),mark,record.body.slice(stop));
      mark.scrollIntoView({block:'center'});
    } else {
      pre.textContent = record.body;
      pre.scrollTop = 0;
    }
  }
  picker.onchange = () => read(Number(picker.value));
  $('source-close').onclick = () => modal.close();
  $('show-source').onclick = () => read(current.entry,current.line);

  function passage(entry,line,label,text) {
    const b = el('button','source passage');
    b.append(el('b','',join(label,'Line '+line)+' ↗'));
    if (text) b.append(el('span','',text));
    b.onclick = () => read(entry,line);
    return b;
  }
  function evidence(box,n) {
    if (isPattern(n)) {
      box.append(el('div','rel-head','Check the examples'));
      for (const ref of n.evidence) {
        const entry = sources.findIndex(s => s?.source === ref.source);
        if (entry < 0) continue;
        const example = byId.get('note-'+entry+'-'+ref.line);
        box.append(passage(entry,ref.line,ref.source,example?.insight?.text));
      }
      return;
    }
    const row = n.insight;
    if (n.direction?.prior && n.direction.prior !== row?.prior)
      box.append(passage(n.entry,n.direction.prior,'Earlier line'));
    if (n.direction?.changed_by)
      box.append(passage(n.entry,n.direction.changed_by,'Later update'));
    if (!row) return;
    if (row.heading) box.append(el('div','info',row.heading));
    if (row.prior) {
      const earlier = byId.get('note-'+n.entry+'-'+row.prior);
      box.append(passage(n.entry,row.prior,'Earlier record',earlier?.insight?.text || earlier?.text));
    }
    const changes = n.neighbors.filter(other => other.entry === n.entry && other.insight?.prior === n.line);
    for (const later of changes.sort((a,b) => a.line-b.line)) {
      const change = later.kind === 'withdrawn' ? 'withdrawal' : later.kind;
      box.append(passage(n.entry,later.line,join('Later '+change,later.insight.date),later.insight.text));
    }
    const labels = {reason:'Why',intended:'Intended result',outcome:'Reported outcome'};
    for (const link of row.links) {
      box.append(passage(n.entry,link.line,labels[link.relation] || 'Context',link.text));
      if (link.chain?.length > 1) {
        const path = el('div','sequence info','Reported sequence');
        link.chain.forEach((line,i) => {
          const step = el('button','link','L'+line);
          step.setAttribute('aria-label','Read line '+line);
          step.onclick = () => read(n.entry,line);
          if (i) path.append('→');
          path.append(step);
        });
        box.append(path);
      }
    }
  }

  function details(n) {
    const box = $('detail');
    box.dataset.kind = n.kind;
    const date = n.direction?.date || n.insight?.date ? 'Written '+format(writtenDate(n)) :
      n.date ? 'Source date '+format(n.date) : '';
    box.replaceChildren(el('div','meta',join(headline(n),date)),el('h1',n.title.length>86?'long':'',n.title));
    const context = !isProject(n) && code(n) ? projectName(code(n)) : '';
    const status = n.insight?.active === false && ['decision','preference'].includes(n.kind)
      ? 'Review in context' : plain(n.status);
    const info = join(context, status === 'project' ? '' : status);
    if (info) box.append(el('div','info',info));
    if (!code(n) && n.scope.size) {
      box.append(el('div','info',Array.from(n.scope,projectName).join(' · ')));
    }
    if (!isProject(n) && n.text && n.text !== n.title && !n.text.endsWith(': '+n.title)) box.append(el('p','',n.text));
    evidence(box,n);
    if (n.source) {
      const source = el('p','source');
      source.append(el('b','',isProject(n) ? 'Project folder' : 'Source'),n.source, n.line ? ' · Line '+n.line : '');
      box.append(source);
    }
    if (sources[n.entry]?.body != null) {
      const link = el('button','link','Read in context ↗');
      link.onclick = () => read(n.entry,n.line);
      box.append(link);
    }
    box.append(el('div','rel-head','Connections · '+n.links.size));
    if (!n.links.size) box.append(el('p','info','No connections recorded.'));
    for (const other of n.neighbors) {
      const b = jumpButton(other,'rel');
      const heading = el('span','rel-title');
      heading.append(el('i','dot'),other.title);
      b.append(heading);
      if (!isProject(other) && code(other) && code(other) !== code(n)) b.append(el('span','info',projectName(code(other))));
      for (const edge of n.links.get(other)) {
        if (edge.kind === 'belongs to' && isProject(n)) {
          b.append(el('small','',plain(other.kind) + (other.line ? ' · Line '+other.line : '')));
          continue;
        }
        const direction = edge.from === n.id ? '→ ' : '← ';
        const label = el('small','',direction + plain(edge.kind));
        label.title = byId.get(edge.from).title + ' → ' + byId.get(edge.to).title;
        b.append(label);
        if (edge.why) b.append(el('p','',edge.why));
      }
      box.append(b);
    }
    box.scrollTop = 0;
  }

  // Keep a bounded number of labeled neighbors readable at every width.
  function slots(count,compact) {
    const ends = [[23,17],[77,83],[77,17],[23,83]];
    if (count === 1) return [[50,17]];
    if (count === 2) return compact ? [[50,17],[50,83]] : [[17,50],[83,50]];
    if (count === 3) return [[50,17],[23,83],[77,83]];
    if (compact || count === 4) return ends;
    const sides = [[17,50],[83,50]];
    if (count === 5) return [[50,14],...sides,[23,84],[77,84]];
    if (count === 6) return [...ends,...sides];
    const upper = [[17,20],[50,13],[83,20]];
    return count === 7 ? [...upper,...sides,[23,84],[77,84]] :
      [...upper,...sides,[17,80],[50,87],[83,80]];
  }
  function layout() {
    const w = $('canvas').clientWidth, h = $('canvas').clientHeight;
    const compact = w < 510 || h < 415;
    const count = current.neighbors.length;
    const previousStart = page*size;
    size = compact ? 4 : 8;
    page = Math.floor(previousStart/size);
    page = Math.min(page,Math.max(0,Math.ceil(count/size)-1));
    const start = page*size;
    const shown = current.neighbors.slice(start,start+size);
    $('prev').disabled = !start;
    $('next').disabled = start+size >= count;
    $('range').textContent = count ? (start+1)+'–'+(start+shown.length)+' of '+count : 'No links';
    const pos = slots(shown.length,compact);
    $('points').replaceChildren();
    $('lines').replaceChildren();
    [current,...shown].forEach((n,i) => {
      const [px,py] = i ? pos[i-1] : [50,50];
      const b = jumpButton(n,'point'+(i ? '' : ' current'));
      b.style.left = px+'%';
      b.style.top = py+'%';
      b.style.width = Math.min(i ? 185 : 242,w*(compact ? (i ? .43 : .59) : (shown.length<=4 && shown.length!==2 ? .37 : .285)))+'px';
      b.append(el('span','type',headline(n)),el('span','name',n.title));
      if (!i) {
        b.title = 'Read '+n.title;
        b.onclick = () => {
          $('detail').focus({preventScroll:true});
          $('detail').scrollTop = 0;
          if (mobile.matches) $('detail').scrollIntoView({block:'start'});
        };
      } else {
        const path = document.createElementNS('http://www.w3.org/2000/svg','path');
        const dx = w*px/100, dy = h*py/100;
        path.setAttribute('d','M '+w/2+' '+h/2+' Q '+(w*.5+dx)*.5+' '+(h*.33+dy*.34)+' '+dx+' '+dy);
        $('lines').append(path);
        const edge = current.links.get(n)[0];
        const reverse = edge.from !== current.id;
        const label = {
          'belongs to':reverse ? 'Contains' : 'Part of',
          'recorded in':reverse ? 'Records' : 'Source',
          'refers to':reverse ? 'Referenced by' : 'Refers to',
          mentions:reverse ? 'Mentioned by' : 'Mentions',
          corrects:reverse ? 'Corrected by' : 'Corrects',
          withdraws:reverse ? 'Withdrawn by' : 'Withdraws',
          'exception to':reverse ? 'Has exception' : 'Exception to',
          holds:reverse ? 'Held by' : 'Holds',
          references:reverse ? 'Referenced by' : 'References',
          example:'Evidence'
        }[edge.kind] || (reverse ? '← ' : '→ ')+plain(edge.kind);
        if (label.length<=16 && w>=560 && h>=535 && shown.length<=4 && shown.length!==2) {
          const tag=el('span','edge-label',label);
          tag.style.left=(20+px*.6)+'%';
          tag.style.top=(23.84+py*.5232)+'%';
          tag.setAttribute('aria-hidden','true');
          $('points').append(tag);
        }
        const reason = current.links.get(n).map(e => join(plain(e.kind),e.why)).join('\n');
        b.title = n.title+'\n'+reason;
        b.setAttribute('aria-description',reason);
        b.onmouseenter = b.onfocus = () => path.classList.add('active');
        b.onmouseleave = b.onblur = () => path.classList.remove('active');
      }
      $('points').append(b);
    });
  }
  const clamp = (v,bound) => Math.max(-bound,Math.min(bound,v));
  function transform() {
    x = clamp(x,$('canvas').clientWidth * zoom*.48);
    y = clamp(y,$('canvas').clientHeight * zoom*.48);
    $('plane').style.transform = 'translate('+x+'px,'+y+'px) scale('+zoom+')';
    $('canvas').classList.toggle('zoomed',zoom > 1);
    $('fit').textContent = Math.round(zoom*100)+'%';
    $('in').disabled = zoom >= 2.5;
    $('out').disabled = zoom <= .75;
  }
  function fit() {
    zoom = 1;
    x = y = 0;
    transform();
  }
  $('fit').onclick = fit;
  $('in').onclick = () => { zoom += .25; transform(); };
  $('out').onclick = () => { zoom -= .25; transform(); };
  $('canvas').onpointerdown = e => {
    if (e.target.closest('button') || e.button !== 0 || drag) return;
    drag = {id:e.pointerId,x:e.clientX-x,y:e.clientY-y};
    $('canvas').setPointerCapture(e.pointerId);
  };
  $('canvas').onpointermove = e => {
    if (drag && drag.id === e.pointerId) {
      x = e.clientX-drag.x;
      y = e.clientY-drag.y;
      transform();
    }
  };
  $('canvas').onlostpointercapture = () => { drag = null; };
  function turn(amount) {
    page += amount;
    layout();
    fit();
  }
  $('prev').onclick = () => turn(-1);
  $('next').onclick = () => turn(1);

  function visit(n,index) {
    drawer(false);
    if (index === undefined) {
      if (n !== current) {
        visits.splice(++cursor);
        visits.push(n);
      }
    } else cursor = index;
    current = n;
    document.title = n.title + ' · Okhema Memory';
    if (index === undefined) {
      const write = visits.length === 1 || location.hash.slice(1) === n.id ? 'replaceState' : 'pushState';
      history[write](state(),'', '#'+n.id);
    }
    $('trail').replaceChildren(...visits.map((v,i) => new Option((i+1)+' · '+v.title,i)));
    $('trail').value = cursor;
    $('back').disabled = cursor <= 0;
    $('forward').disabled = cursor >= visits.length-1;
    for (const b of $('results').children) {
      if (b.dataset.node === n.id) b.setAttribute('aria-current','true');
      else b.removeAttribute('aria-current');
    }
    showPin();
    details(n);
    page = 0;
    layout();
    fit();
    if (mobile.matches) window.scrollTo(0,0);
  }
  function go(index) {
    if (visits[index] && index !== cursor) history.go(index-cursor);
  }
  $('back').onclick = () => go(cursor-1);
  $('forward').onclick = () => go(cursor+1);
  $('trail').onchange = () => go(Number($('trail').value));
  window.onpopstate = event => {
    const entry = event.state;
    const n = byId.get(location.hash.slice(1)) || initial;
    if (entry?.map === session && visits[entry.cursor] === n) {
      visit(n,entry.cursor);
    } else {
      visits.length = 0;
      current = null;
      cursor = -1;
      visit(n);
    }
  };
  const summary = $('summary'), filter = $('scope-filter');
  const lenses = ['priorities','profile','relationships'];
  for (const p of projects) filter.add(new Option(p.title,code(p)));
  let lens = lenses[0];
  const dependency = new Map(edges.filter(e => e.kind === 'depends on').map(e => [e.from,byId.get(e.to)]));
  const byDate = (a,b) => (b.direction?.date || '').localeCompare(a.direction?.date || '') || recent(a,b);
  const byReview = (a,b) => (a.direction?.review_on || 'z').localeCompare(b.direction?.review_on || 'z') || byDate(a,b);
  function overview() {
    const list = $('summary-list'), scope = filter.value;
    const selected = nodes.filter(n => !scope || code(n) === scope ||
      (['pattern','concept','tool','depends on'].includes(n.kind) && n.scope.has(scope)));
    const shown = new Set();
    list.replaceChildren();
    summary.scrollTop = 0;
    for (const name of lenses) $(name).setAttribute('aria-pressed',String(name === lens));
    function group(title, matches, sort = byDate) {
      const items = selected.filter(n => !shown.has(n) && matches(n)).sort(sort);
      if (!items.length) return;
      list.append(el('h3','',title+' · '+items.length));
      for (const n of items) {
        shown.add(n);
        const b = jumpButton(n,'record');
        b.onclick = () => {
          summary.close();
          visit(n);
          $('detail').focus({preventScroll:!mobile.matches});
        };
        const target = dependency.get(n.id);
        const label = target ? projectName(code(n))+' → '+target.title : n.title;
        const where = Array.from(n.scope,projectName).join(', ');
        const reason = n.direction?.attention;
        const detail = join(headline(n),where,n.line && 'Line '+n.line,
          plain(reason),plain(n.direction?.reason),isPattern(n) && 'Unconfirmed');
        b.append(el('b','',label),el('span','info',detail));
        list.append(b);
      }
    }
    let note;
    if (lens === 'priorities') {
      note = 'As of '+format(generated)+'. Review dates are reminders in this snapshot. Check the original before acting.';
      group('Review first',n => section(n) === 0 || n.direction?.attention === 'check_date');
      group('Deadlines · due or within seven days',n => n.direction?.attention?.startsWith('deadline_'),byReview);
      group('Planning windows · open or approaching',n => n.direction?.attention?.startsWith('planning_'),byReview);
      group('Ready for review',n => n.direction?.attention === 'review_due',byReview);
      group('In the next seven days',n => n.direction?.attention === 'review_soon',byReview);
      group('Check if still open · 14 days or older',n => n.direction?.attention === 'check_status');
      group('Changes to current direction',n => section(n) === 1 && n.direction?.prior);
      group('Current direction',n => section(n) === 1);
      group('Other open threads',n => section(n) === 2,byReview);
      group('Earlier or closed',n => section(n) === 5);
    } else if (lens === 'profile') {
      note = 'From selected notes only. Check conditions and corrections before using a preference. For confirmed settings, run okhema profile show with the project path in a private session.';
      group('Corrections and limits',n => ['exception','correction','hold','withdrawn','restriction','blocked'].includes(n.kind));
      group('Preferences in your notes',n => n.kind === 'preference');
      group('Where choices differ',n => n.comparison === 'contrast');
      group('Possible patterns',n => isPattern(n) && n.comparison !== 'recurring_subject');
      group('Decisions and reasons',n => ['decision','reason','rationale','why'].includes(n.kind));
    } else {
      note = 'Arrows point from a project to what it depends on. Shared wording suggests a connection to inspect.';
      group('Project dependencies',n => dependency.has(n.id),alpha);
      group('Other dependency notes',n => n.kind === 'depends on');
      group('People and roles',n => ['person','role'].includes(n.kind),alpha);
      // The hub links every occurrence, including those outside the project filter.
      group('Shared tools',n => n.kind === 'tool' && n.scope.size > 1 &&
        [...n.links.values()].some(links => links.some(e => e.to === n.id && e.kind === 'mentions')),alpha);
      group('Choices across projects',n => isPattern(n) && n.scope.size > 1);
      group('Shared wording',n => n.kind === 'concept' && n.scope.size > 1,alpha);
      group('Explore each project',isProject,alpha);
    }
    $('summary-note').textContent = note;
    if (!shown.size) list.append(el('p','','No matching records in this selection.'));
  }
  $('overview').onclick = () => { overview(); summary.showModal(); };
  $('summary-close').onclick = () => summary.close();
  filter.onchange = overview;
  for (const name of lenses) $(name).onclick = () => { lens = name; overview(); };
  $('help').onclick = () => $('guide').showModal();
  $('close').onclick = () => $('guide').close();
  document.addEventListener('keydown',e => {
    if (summary.open || $('source-reader').open || $('guide').open || e.altKey || e.ctrlKey || e.metaKey || e.isComposing) return;
    if (e.key === 'Escape') {
      drawer(false);
      if (narrow.matches) $('open').focus();
      else $('canvas').focus();
      return;
    }
    if ((e.target === $('search') || e.target.matches('.item')) && ['ArrowUp','ArrowDown'].includes(e.key)) {
      e.preventDefault();
      const items = [...$('results').querySelectorAll('.item')];
      const index = items.indexOf(e.target);
      const next = index + (e.key === 'ArrowUp' ? -1 : 1);
      if (next < 0) $('search').focus();
      else if (items[next]) {
        items.forEach((item,i) => { item.tabIndex = i === next ? 0 : -1; });
        items[next].focus();
      }
      return;
    }
    if (e.target === $('search') && e.key === 'Enter') {
      $('results').querySelector('button')?.click();
      return;
    }
    if (e.target.matches('input,select')) return;
    const shortcuts = {'/':() => drawer(true),'?':() => $('help').click(),
      p:() => $('pin').click(),'+':() => $('in').click(),'-':() => $('out').click(),'0':fit};
    if (Object.hasOwn(shortcuts,e.key)) {
      e.preventDefault();
      shortcuts[e.key]();
    } else if (e.target === $('canvas') && e.key.startsWith('Arrow')) {
      e.preventDefault();
      x += e.key === 'ArrowLeft' ? 40 : e.key === 'ArrowRight' ? -40 : 0;
      y += e.key === 'ArrowUp' ? 40 : e.key === 'ArrowDown' ? -40 : 0;
      transform();
    }
  });
  const restored = history.state?.mode;
  changeMode(['decisions','timeline','browse'].includes(restored) ? restored : 'browse');
  visit(byId.get(location.hash.slice(1)) || initial);
  new ResizeObserver(() => {
    const active = document.activeElement.closest('.point')?.dataset.node;
    layout();
    transform();
    if (active) [...$('points').children].find(b=>b.dataset.node===active)?.focus({preventScroll:true});
  }).observe($('canvas'));
})();
