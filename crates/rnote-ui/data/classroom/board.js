'use strict';
// The presentation uses document coordinates. Native I/O runs in the Windows host.
// OlaTeacher uses Lucide action and file icons. See LUCIDE-LICENSE.
const icons = {
  menu: '<path d="m6 9 6 6 6-6"></path>',
  folder:
    '<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"></path>',
  fullscreen:
    '<path d="M8 3H5a2 2 0 0 0-2 2v3"></path><path d="M21 8V5a2 2 0 0 0-2-2h-3"></path><path d="M3 16v3a2 2 0 0 0 2 2h3"></path><path d="M16 21h3a2 2 0 0 0 2-2v-3"></path>',
  cursor:
    '<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"></path>',
  pen: '<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"></path><path d="m15 5 4 4"></path>',
  eraser:
    '<path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21"></path><path d="m5.082 11.09 8.828 8.828"></path>',
  shape:
    '<path d="M3 7V5a2 2 0 0 1 2-2h2"></path><path d="M17 3h2a2 2 0 0 1 2 2v2"></path><path d="M21 17v2a2 2 0 0 1-2 2h-2"></path><path d="M7 21H5a2 2 0 0 1-2-2v-2"></path><g transform="translate(5 5) scale(.58)"><path d="M13.73 4a2 2 0 0 0-3.46 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"></path></g>',
  undo: '<path d="M9 14 4 9l5-5"></path><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"></path>',
  redo: '<path d="m15 14 5-5-5-5"></path><path d="M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"></path>',
  plus: '<path d="M5 12h14"></path><path d="M12 5v14"></path>',
  minus: '<path d="M5 12h14"></path>',
  left: '<path d="m15 18-6-6 6-6"></path>',
  right: '<path d="m9 18 6-6-6-6"></path>',
  x: '<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>',
  image:
    '<rect width="18" height="18" x="3" y="3" rx="2" ry="2"></rect><circle cx="9" cy="9" r="2"></circle><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"></path>',
  pdf: '<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"></path><path d="M14 2v5a1 1 0 0 0 1 1h5"></path><path d="M10 9H8"></path><path d="M16 13H8"></path><path d="M16 17H8"></path>',
  html: '<path d="M4 12.15V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.706.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2h-3.35"></path><path d="M14 2v5a1 1 0 0 0 1 1h5"></path><path d="m5 16-3 3 3 3"></path><path d="m9 22 3-3-3-3"></path>',
};
function svgIcon(name) {
  return '<svg aria-hidden="true" class="icon" viewBox="0 0 24 24">' + icons[name] + '</svg>';
}
document.querySelectorAll('[data-icon]').forEach((node) => (node.outerHTML = svgIcon(node.dataset.icon)));
const $ = (id) => document.getElementById(id);
const NS = 'http://www.w3.org/2000/svg';
function svg(name, attrs) {
  const node = document.createElementNS(NS, name);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  return node;
}
function button(label, handler, className = 'act') {
  const b = document.createElement('button');
  b.className = className;
  b.textContent = label;
  b.addEventListener('click', handler);
  return b;
}
let noticeTimer;
function notify(message) {
  clearTimeout(noticeTimer);
  $('notice').textContent = message;
  $('notice').hidden = false;
  noticeTimer = setTimeout(() => ($('notice').hidden = true), 2100);
}
function point(x, y) {
  return { x, y };
}
function distance(a, b) {
  return Math.hypot(a.x - b.x, a.y - b.y);
}
function box(points) {
  const xs = points.map((p) => p.x),
    ys = points.map((p) => p.y);
  return {
    x: Math.min(...xs),
    y: Math.min(...ys),
    w: Math.max(...xs) - Math.min(...xs),
    h: Math.max(...ys) - Math.min(...ys),
  };
}
function inBox(p, b, slack = 0) {
  return p.x >= b.x - slack && p.x <= b.x + b.w + slack && p.y >= b.y - slack && p.y <= b.y + b.h + slack;
}
function pathData(points) {
  return points.map((p, i) => (i ? 'L' : 'M') + p.x.toFixed(1) + ' ' + p.y.toFixed(1)).join(' ');
}
const inkColor = '#2e4438',
  tri = [point(891, 100), point(757, 395), point(1065, 395)];
let id = 0;
function stroke(pts, color = inkColor) {
  return { id: ++id, type: 'ink', pts, color };
}
function shape(kind, pts, color = inkColor) {
  return { id: ++id, type: 'shape', kind, pts, color };
}
function rough(a, b, offsets) {
  return [
    a,
    ...offsets.map(([t, dx, dy]) => point(a.x + (b.x - a.x) * t + dx, a.y + (b.y - a.y) * t + dy)),
    b,
  ];
}
const starter = [
  stroke(
    rough(tri[0], tri[1], [
      [0.24, 2, 0],
      [0.48, -2, 2],
      [0.79, 2, 0],
    ])
  ),
  stroke(
    rough(tri[1], tri[2], [
      [0.23, 0, 1.2],
      [0.56, 0, -2.1],
      [0.86, 0, 1],
    ])
  ),
  stroke(
    rough(tri[2], tri[0], [
      [0.19, -2, 1],
      [0.44, 3, -1],
      [0.75, -2, 0],
    ])
  ),
];
const model = {
  pages: [
    { lesson: true, items: starter },
    { lesson: false, items: [] },
  ],
  page: 0,
  tool: 'pen',
  color: inkColor,
  selected: null,
  zoom: 1,
};
let undoStack = [],
  redoStack = [],
  pending = null,
  gesture = null;
function page() {
  return model.pages[model.page];
}
function snapshot() {
  return JSON.stringify({ pages: model.pages, page: model.page });
}
function record(before) {
  if (before === snapshot()) return;
  undoStack.push(before);
  if (undoStack.length > 36) undoStack.shift();
  redoStack = [];
}
function restore(from, to) {
  if (!from.length) return;
  to.push(snapshot());
  const saved = JSON.parse(from.pop());
  model.pages = saved.pages;
  model.page = saved.page;
  model.selected = null;
  cancelCandidate();
  render();
}
const shapeNames = { line: '直线段', triangle: '三角形', rect: '矩形', circle: '圆', ellipse: '椭圆' };

const requests = new Map();
let sequence = 0;
function native(action, args = {}) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    const timeout = setTimeout(() => {
      requests.delete(id);
      reject(new Error('白板操作超时，请重试'));
    }, 60000);
    requests.set(id, { resolve, reject, timeout });
    window.ipc.postMessage(JSON.stringify({ id, action, args }));
  });
}
window.classroomReply = (id, ok, value) => {
  const job = requests.get(id);
  if (!job) return;
  clearTimeout(job.timeout);
  requests.delete(id);
  if (ok) job.resolve(value);
  else job.reject(new Error(value));
};
const report = (err) => notify(err.message || '操作失败，请重试');
const resources = [];
let filter = 'all',
  previousFocus = null,
  connected = false,
  currentPair = null,
  lastRevision = null,
  polling = false;
const assetUrl = (id) => '/assets/' + encodeURIComponent(id);
async function refreshClassroom() {
  if (polling) return;
  polling = true;
  try {
    const state = await native('state');
    connected = state.online;
    $('pair').querySelector('span:last-child').textContent = connected ? '课堂连接' : '局域网未连';
    $('pair').querySelector('.lamp').style.background = connected ? '' : '#919c91';
    if (state.revision !== lastRevision) {
      const files = await native('files');
      resources.splice(0, resources.length, ...files);
      listFiles();
      if (lastRevision !== null) notify('收到新的课堂资料');
      lastRevision = state.revision;
    }
    if (currentPair && !$('modal').hidden) {
      currentPair.pending.textContent = state.pending ? state.pending + ' 请求配对' : '';
      currentPair.choices.hidden = !state.pending;
    }
  } catch (err) {
    if (lastRevision === null) report(err);
  } finally {
    polling = false;
  }
}

function openDrawer(open) {
  $('drawer').hidden = !open;
  $('workspace').classList.toggle('drawer-open', open);
  $('library').setAttribute('aria-expanded', String(open));
  $('ink-palette').hidden = true;
}
function showModal(title) {
  if ($('modal').hidden) previousFocus = document.activeElement;
  $('modal-title').textContent = title;
  $('modal-content').replaceChildren();
  $('modal').hidden = false;
  $('modal-close').focus();
  return $('modal-content');
}
function paragraph(str) {
  const el = document.createElement('p');
  el.textContent = str;
  return el;
}
function closeModal() {
  if ($('modal').hidden) return;
  currentPair = null;
  $('modal').hidden = true;
  if (previousFocus?.isConnected) previousFocus.focus();
}
async function insertPicture(file) {
  try {
    const image = new Image();
    image.src = assetUrl(file.id);
    await image.decode();
    const size = Math.min(430 / image.width, 320 / image.height);
    const w = image.width * size,
      h = image.height * size;
    const old = snapshot();
    const pic = {
      id: ++id,
      type: 'image',
      asset: file.id,
      pts: [point(605 - w / 2, 263.5 - h / 2), point(605 + w / 2, 263.5 + h / 2)],
      color: '#506a57',
    };
    page().items.push(pic);
    model.selected = pic.id;
    setTool('select');
    record(old);
    closeModal();
    openDrawer(false);
    render();
    notify('图片已插入本页');
  } catch (err) {
    report(err);
  }
}
async function preview(file) {
  const body = showModal(file.name);
  if (file.type === 'image') {
    const image = new Image();
    image.src = assetUrl(file.id);
    image.alt = file.name;
    image.className = 'preview-thumb';
    body.append(
      image,
      button('插入白板', () => insertPicture(file), 'act primary')
    );
  } else if (file.kind === 'html') {
    try {
      const source = await native('teachingPage', { id: file.id });
      if ($('modal').hidden || $('modal-title').textContent !== file.name) return;
      const frame = document.createElement('iframe');
      frame.title = file.name;
      frame.setAttribute('sandbox', '');
      frame.style.cssText = 'width:100%;height:min(55vh,480px);border:0';
      frame.srcdoc =
        '<meta http-equiv="Content-Security-Policy" content="default-src &#39;none&#39;; style-src &#39;unsafe-inline&#39;; img-src data:; form-action &#39;none&#39;; base-uri &#39;none&#39;">' +
        source;
      body.append(frame);
    } catch (err) {
      report(err);
    }
  } else {
    native('openFile', { id: file.id }).then(closeModal).catch(report);
  }
}
function receivedTime(timestamp) {
  const t = new Date(timestamp * 1000),
    now = new Date();
  const day = t.toDateString() === now.toDateString() ? '今天' : t.toLocaleDateString('zh-CN');
  return day + ' ' + [t.getHours(), t.getMinutes()].map((n) => String(n).padStart(2, '0')).join(':');
}

function listFiles() {
  document.querySelector('#library .pill-count').textContent = resources.length;
  const list = $('file-list');
  list.replaceChildren();
  document
    .querySelectorAll('[data-filter]')
    .forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.filter === filter)));
  const matches = resources.filter((f) => filter === 'all' || f.type === filter);
  if (!matches.length) list.append(paragraph('暂无收到的资料'));
  for (const f of matches) {
    const row = document.createElement('article');
    row.className = 'item';
    const title = document.createElement('div');
    title.className = 'row-title';
    const badge = document.createElement('span');
    badge.className = 'file-icon ' + f.kind;
    badge.innerHTML = svgIcon(f.kind);
    const text = document.createElement('div'),
      name = document.createElement('strong'),
      meta = document.createElement('small');
    name.textContent = f.name;
    meta.textContent = f.sender + ' · ' + receivedTime(f.savedAt);
    text.append(name, meta);
    title.append(badge, text);
    const actions = document.createElement('div');
    actions.className = 'item-actions';
    actions.append(button('打开', () => preview(f)));
    if (f.type === 'image') actions.append(button('插入白板', () => insertPicture(f), 'act primary'));
    row.append(title, actions);
    list.append(row);
  }
}
async function showPair() {
  const body = showModal('课堂连接');
  try {
    const info = await native('connection');
    if ($('modal').hidden || $('modal-title').textContent !== '课堂连接') return;
    const dl = document.createElement('dl');
    const line = (label, value) => {
      const dt = document.createElement('dt'),
        dd = document.createElement('dd');
      dt.textContent = label;
      dd.textContent = value;
      dd.style.overflowWrap = 'anywhere';
      dl.append(dt, dd);
      return dd;
    };
    line('大屏名称', info.name);
    line('局域网地址', info.addresses.join(' / ') || '网络未连接');
    line('证书指纹', info.fingerprint);
    const code = line('配对短码', '');
    code.className = 'pair-code';
    body.append(dl, paragraph('在欧拉老师 PC 点「发送到大屏」，核对屏名和指纹后输入六位短码。'));
    const actions = document.createElement('div');
    actions.className = 'pop-actions';
    const issue = button(
      '获取配对码',
      async () => {
        try {
          const n = await native('code');
          code.textContent = n.slice(0, 3) + ' ' + n.slice(3);
        } catch (err) {
          report(err);
        }
      },
      'act primary'
    );
    issue.disabled = !info.fingerprint;
    const pending = paragraph(''),
      choices = document.createElement('div');
    choices.className = 'pop-actions';
    choices.hidden = true;
    for (const [label, allow] of [
      ['拒绝', false],
      ['允许配对', true],
    ]) {
      choices.append(
        button(
          label,
          () =>
            native('decide', { allow })
              .then(() => {
                code.textContent = '';
                choices.hidden = true;
                notify(allow ? '已允许配对' : '已拒绝配对');
              })
              .catch(report),
          allow ? 'act primary' : 'act'
        )
      );
    }
    actions.append(issue);
    body.append(actions, pending, choices);
    currentPair = { pending, choices };
    refreshClassroom();
  } catch (err) {
    report(err);
  }
}

function setTool(tool) {
  cancelCandidate();
  model.tool = tool;
  $('board').dataset.tool = tool;
  $('ink-palette').hidden = true;
  document.querySelectorAll('button[data-tool]').forEach((b) => {
    b.classList.toggle('active', b.dataset.tool === tool);
    b.setAttribute('aria-pressed', String(b.dataset.tool === tool));
  });
}
function cancelCandidate() {
  pending = null;
  $('candidates').hidden = true;
}
function renderNotes(show) {
  const g = $('figure-notes');
  g.replaceChildren();
  if (!show) return;
  const vertex = (x, y, label) => {
    const t = svg('text', { x, y, class: 'letter' });
    t.textContent = label;
    g.append(t);
  };
  const angle = (a, b, c, label, lx, ly, r, color) => {
    const unit = (p) => {
      const d = distance(a, p);
      return point(a.x + ((p.x - a.x) * r) / d, a.y + ((p.y - a.y) * r) / d);
    };
    const p = unit(b),
      q = unit(c);
    const sweep = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0 ? 1 : 0;
    const arc = 'M' + p.x + ' ' + p.y + ' A' + r + ' ' + r + ' 0 0 ' + sweep + ' ' + q.x + ' ' + q.y;
    g.append(
      svg('path', {
        d: 'M' + a.x + ' ' + a.y + 'L' + p.x + ' ' + p.y + arc.substring(arc.indexOf(' A')) + 'Z',
        fill: color,
        opacity: 0.19,
      })
    );
    g.append(svg('path', { d: arc, fill: 'none', stroke: color, 'stroke-width': 2.2 }));
    const t = svg('text', { x: lx, y: ly, class: 'annotation' });
    t.textContent = label;
    g.append(t);
  };
  vertex(883, 83, 'A');
  vertex(718, 416, 'B');
  vertex(1070, 416, 'C');
  angle(tri[0], tri[1], tri[2], '55°', 884, 177, 46, '#b68b3c');
  angle(tri[1], tri[0], tri[2], '65°', 805, 373, 45, '#5e936d');
  angle(tri[2], tri[1], tri[0], '?', 1007, 370, 46, '#bd913f');
}
function spin(p, center, angle) {
  const x = p.x - center.x,
    y = p.y - center.y,
    cs = Math.cos(angle),
    sn = Math.sin(angle);
  return point(center.x + x * cs - y * sn, center.y + x * sn + y * cs);
}
function bounds(item) {
  if (item.type === 'shape' && ['circle', 'ellipse'].includes(item.kind)) {
    const [a, b] = item.pts;
    const rx = Math.abs(b.x - a.x),
      ry = item.kind === 'circle' ? rx : Math.abs(b.y - a.y);
    const ang = item.angle || 0,
      w = Math.hypot(rx * Math.cos(ang), ry * Math.sin(ang)),
      h = Math.hypot(rx * Math.sin(ang), ry * Math.cos(ang));
    return { x: a.x - w, y: a.y - h, w: 2 * w, h: 2 * h };
  }
  return box(item.pts);
}
function objNode(item) {
  const [a, b] = item.pts;
  const p = item.pts;
  let el;
  if (item.type === 'image') {
    const v = bounds(item);
    el = svg('image', {
      x: v.x,
      y: v.y,
      width: v.w,
      height: v.h,
      href: assetUrl(item.asset),
      preserveAspectRatio: 'none',
    });
  } else if (item.type === 'ink') {
    el = svg('path', { d: pathData(p), fill: 'none' });
  } else if (item.kind === 'ellipse' || item.kind === 'circle') {
    const rx = Math.abs(b.x - a.x),
      ry = item.kind === 'circle' ? rx : Math.abs(b.y - a.y);
    el = svg('ellipse', {
      cx: a.x,
      cy: a.y,
      rx,
      ry,
      fill: 'none',
      transform: 'rotate(' + ((item.angle || 0) * 180) / Math.PI + ' ' + a.x + ' ' + a.y + ')',
    });
  } else if (item.kind === 'rect' && p.length === 4) {
    el = svg('path', { d: pathData(p) + 'Z', fill: 'none' });
  } else if (item.kind === 'rect') {
    const v = bounds(item);
    el = svg('rect', { x: v.x, y: v.y, width: v.w, height: v.h, fill: 'none' });
  } else {
    el = svg('path', { d: pathData(p) + (item.kind === 'triangle' ? 'Z' : ''), fill: 'none' });
  }
  if (item.type !== 'image') {
    el.setAttribute('stroke', item.color);
    el.setAttribute('stroke-width', '4.1');
    el.setAttribute('stroke-linejoin', 'round');
    el.setAttribute('stroke-linecap', 'round');
  }
  el.dataset.object = item.id;
  return el;
}
function renderSelected() {
  const g = $('selected');
  g.replaceChildren();
  const o = page().items.find((item) => item.id === model.selected);
  if (!o) return;
  const b = bounds(o);
  g.append(
    svg('rect', {
      x: b.x - 5,
      y: b.y - 5,
      width: b.w + 10,
      height: b.h + 10,
      fill: 'none',
      stroke: '#2e8d72',
      'stroke-dasharray': '7 6',
      'stroke-width': 1.5,
      'pointer-events': 'none',
    })
  );
  if (o.type !== 'shape') return;
  const handles =
    o.kind === 'circle' || o.kind === 'ellipse'
      ? [
          { p: point(o.pts[1].x, o.pts[0].y), index: 1 },
          ...(o.kind === 'ellipse' ? [{ p: point(o.pts[0].x, o.pts[1].y), index: 2 }] : []),
        ]
      : o.pts.map((p, index) => ({ p, index }));
  const scale = $('world').getScreenCTM()?.a || 1;
  for (const handle of handles) {
    const index = handle.index,
      p = o.kind === 'ellipse' ? spin(handle.p, o.pts[0], o.angle || 0) : handle.p;
    g.append(
      svg('circle', {
        cx: p.x,
        cy: p.y,
        r: 6.8,
        fill: '#fffef8',
        stroke: '#117056',
        'stroke-width': 2.4,
        'pointer-events': 'none',
      })
    );
    const hit = svg('circle', { cx: p.x, cy: p.y, r: Math.max(10, 24 / scale), fill: 'transparent' });
    hit.dataset.handle = index;
    hit.style.cursor = 'grab';
    g.append(hit);
  }
  if (o.kind === 'circle') return;
  const x = b.x + b.w / 2,
    y = b.y + b.h + 28;
  g.append(svg('line', { x1: x, y1: b.y + b.h + 5, x2: x, y2: y, stroke: '#328066', 'stroke-width': 1.2 }));
  g.append(svg('circle', { cx: x, cy: y, r: 10, fill: '#fffef8', stroke: '#328066', 'stroke-width': 1.7 }));
  const glyph = svg('svg', {
    x: x - 7,
    y: y - 7,
    width: 14,
    height: 14,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: '#216d52',
    'stroke-width': 2,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
    'pointer-events': 'none',
  });
  glyph.innerHTML =
    '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path>';
  g.append(glyph);
  const rotate = svg('circle', { cx: x, cy: y, r: Math.max(12, 24 / scale), fill: 'transparent' });
  rotate.dataset.handle = 'rotate';
  rotate.style.cursor = 'grab';
  g.append(rotate);
}
function hasNotes(cur) {
  return (
    cur.items.filter((o) => o.type === 'ink' && o.id <= 3).length === 3 ||
    cur.items.some((o) => o.kind === 'triangle' && tri.every((v) => o.pts.some((p) => distance(v, p) < 9)))
  );
}
function render() {
  const cur = page();
  $('world').setAttribute('transform', 'translate(600 280) scale(' + model.zoom + ') translate(-600 -280)');
  $('lesson').style.display = cur.lesson ? '' : 'none';
  renderNotes(cur.lesson && hasNotes(cur));
  const objects = $('objects');
  objects.replaceChildren(...cur.items.map(objNode));
  renderSelected();
  $('pages').textContent = model.page + 1 + ' / ' + model.pages.length;
  $('prev').disabled = model.page === 0;
  $('next').disabled = model.page === model.pages.length - 1;
  $('undo').disabled = undoStack.length === 0;
  $('redo').disabled = redoStack.length === 0;
  $('scale').textContent = Math.round(model.zoom * 100) + '%';
  $('smaller').disabled = model.zoom <= 0.75;
  $('larger').disabled = model.zoom >= 1.5;
}

// Coordinates are always stored in page units, independent of viewport zoom.
function local(event) {
  const p = new DOMPoint(event.clientX, event.clientY).matrixTransform($('world').getScreenCTM().inverse());
  return point(p.x, p.y);
}
function lineError(p, a, b) {
  const dx = b.x - a.x,
    dy = b.y - a.y,
    n = dx * dx + dy * dy;
  if (n === 0) return distance(p, a);
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / n));
  return Math.hypot(p.x - a.x - t * dx, p.y - a.y - t * dy);
}
function simplify(p, eps) {
  if (p.length < 3) return p;
  let best = 0,
    split = 0;
  for (let i = 1; i < p.length - 1; i++) {
    const e = lineError(p[i], p[0], p[p.length - 1]);
    if (e > best) {
      best = e;
      split = i;
    }
  }
  if (best <= eps) return [p[0], p[p.length - 1]];
  return [...simplify(p.slice(0, split + 1), eps).slice(0, -1), ...simplify(p.slice(split), eps)];
}
function classify(inks) {
  const points = inks.flatMap((o) => o.pts),
    bounds = box(points),
    size = Math.hypot(bounds.w, bounds.h);
  if (size < 14 || points.length < 2) return null;
  const eps = Math.max(2, size * 0.055);
  if (
    inks.length === 1 &&
    distance(points[0], points.at(-1)) > size * 0.65 &&
    points.every((p) => lineError(p, points[0], points.at(-1)) < eps)
  )
    return { kind: 'line', pts: [points[0], points.at(-1)] };
  let chain = inks[0].pts.slice();
  const rest = inks.slice(1);
  while (rest.length) {
    let score = Infinity,
      at = -1,
      reverse = false;
    rest.forEach((item, i) => {
      for (const rev of [false, true]) {
        const d = distance(chain.at(-1), rev ? item.pts.at(-1) : item.pts[0]);
        if (d < score) {
          score = d;
          at = i;
          reverse = rev;
        }
      }
    });
    if (score > size * 0.18) return null;
    const item = rest.splice(at, 1)[0];
    chain = chain.concat(reverse ? item.pts.toReversed() : item.pts);
  }
  if (distance(chain[0], chain.at(-1)) > size * 0.2) return null;
  const verts = simplify(chain, eps).slice(0, -1);
  if (verts.length === 3) return { kind: 'triangle', pts: verts };
  if (verts.length === 4) {
    const orthogonal = verts.every((p, i) => {
      const a = verts[(i + 3) % 4],
        b = verts[(i + 1) % 4],
        den = distance(a, p) * distance(b, p) || 1;
      return Math.abs(((a.x - p.x) * (b.x - p.x) + (a.y - p.y) * (b.y - p.y)) / den) < 0.32;
    });
    if (orthogonal) {
      const a = verts[0],
        b = verts[1],
        len = distance(a, b) || 1,
        u = point((b.x - a.x) / len, (b.y - a.y) / len),
        v = point(-u.y, u.x);
      const toBasis = (p, w) => (p.x - a.x) * w.x + (p.y - a.y) * w.y;
      const q = box(points.map((p) => point(toBasis(p, u), toBasis(p, v))));
      const fromBasis = (x, y) => point(a.x + x * u.x + y * v.x, a.y + x * u.y + y * v.y);
      return {
        kind: 'rect',
        pts: [
          fromBasis(q.x, q.y),
          fromBasis(q.x + q.w, q.y),
          fromBasis(q.x + q.w, q.y + q.h),
          fromBasis(q.x, q.y + q.h),
        ],
      };
    }
  }
  if (bounds.w < 9 || bounds.h < 9) return null;
  const mid = point(bounds.x + bounds.w / 2, bounds.y + bounds.h / 2),
    rx = bounds.w / 2,
    ry = bounds.h / 2;
  const radial =
    points.reduce((sum, p) => sum + Math.abs(Math.hypot((p.x - mid.x) / rx, (p.y - mid.y) / ry) - 1), 0) /
    points.length;
  if (radial > 0.15) return null;
  const ratio = Math.min(rx, ry) / Math.max(rx, ry);
  return {
    kind: ratio > 0.94 ? 'circle' : 'ellipse',
    pts: [mid, point(mid.x + rx, mid.y + ry)],
    ambiguous: ratio > 0.84 && ratio <= 0.94,
  };
}

function applyFit(kind) {
  if (!pending) return;
  const { fit, sourceIds, color } = pending,
    old = snapshot();
  let pts = fit.pts.map((p) => ({ ...p }));
  if (kind === 'circle') {
    const r = (Math.abs(pts[1].x - pts[0].x) + Math.abs(pts[1].y - pts[0].y)) / 2;
    pts[1] = point(pts[0].x + r, pts[0].y + r);
  }
  if (kind === 'rect' && pts.length === 2) {
    const [a, b] = pts;
    pts = [a, point(b.x, a.y), b, point(a.x, b.y)];
  }
  const obj = shape(kind, pts, color);
  page().items = page().items.filter((o) => !sourceIds.includes(o.id));
  page().items.push(obj);
  model.selected = obj.id;
  setTool('select');
  record(old);
  render();
  notify('已转为' + shapeNames[kind]);
}
async function convert(region) {
  cancelCandidate();
  const state = snapshot(),
    tool = model.tool,
    items = page().items;
  const inks = items.filter((o) => o.type === 'ink' && o.pts.every((p) => inBox(p, region, 7)));
  let fit = null;
  try {
    if (inks.length) {
      fit = await native('fitInk', { strokes: inks.map((o) => o.pts.map((p) => [p.x, p.y])) });
      if (!fit) {
        const extra = classify(inks);
        if (extra && !['triangle', 'circle'].includes(extra.kind)) fit = extra;
      }
    } else {
      for (const pic of items.filter((o) => o.type === 'image').reverse()) {
        const b = bounds(pic);
        if (
          region.x > b.x + b.w ||
          region.y > b.y + b.h ||
          region.x + region.w < b.x ||
          region.y + region.h < b.y
        )
          continue;
        fit = await native('fitImage', { id: pic.asset, bounds: b, region });
        if (fit) break;
      }
    }
    if (state !== snapshot() || model.tool !== tool) return;
    if (!fit) {
      notify('未找到明确图形，可缩小选区再试');
      return;
    }
    pending = { fit, sourceIds: inks.map((o) => o.id), color: inks[0]?.color || inkColor };
    if (!fit.ambiguous) {
      applyFit(fit.kind);
      return;
    }
    const ac = $('candidate-actions');
    ac.replaceChildren(
      button('圆', () => applyFit('circle'), 'act primary'),
      button('椭圆', () => applyFit('ellipse')),
      button('保留原样', cancelCandidate)
    );
    $('candidates').hidden = false;
  } catch (err) {
    report(err);
  }
}

// Keep pointer events on the stable SVG root while temporary handles are redrawn.
function handleAt(p) {
  for (const hit of $('selected').querySelectorAll('[data-handle]')) {
    const c = point(Number(hit.getAttribute('cx')), Number(hit.getAttribute('cy')));
    if (distance(p, c) <= Number(hit.getAttribute('r'))) return hit.dataset.handle;
  }
  return undefined;
}
function objectAt(p) {
  return page()
    .items.toReversed()
    .find((o) => {
      if (!inBox(p, bounds(o), 10)) return false;
      if (o.type !== 'ink') return true;
      return o.pts.some((q, i) => i && lineError(p, o.pts[i - 1], q) < 12);
    });
}
function drawGesture() {
  const g = $('gesture');
  g.replaceChildren();
  if (!gesture) return;
  if (gesture.mode === 'geo') {
    const v = box([gesture.start, gesture.last]);
    g.append(
      svg('rect', {
        x: v.x,
        y: v.y,
        width: v.w,
        height: v.h,
        rx: 4,
        fill: '#289c791a',
        stroke: '#1b8060',
        'stroke-dasharray': '8 5',
        'stroke-width': 2,
      })
    );
  } else if (gesture.mode === 'pen') {
    g.append(
      svg('path', {
        d: pathData(gesture.points),
        fill: 'none',
        stroke: model.color,
        'stroke-width': 4,
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      })
    );
  }
}
function moveSelection(p) {
  const o = page().items.find((o) => o.id === model.selected);
  if (!o) return;
  const data = gesture,
    orig = data.original;
  if (data.mode === 'move') {
    const dx = p.x - data.start.x,
      dy = p.y - data.start.y;
    o.pts = orig.map((q) => point(q.x + dx, q.y + dy));
    return;
  }
  const i = data.index;
  if (i === 'rotate') {
    const c = data.center,
      delta = Math.atan2(p.y - c.y, p.x - c.x) - Math.atan2(data.start.y - c.y, data.start.x - c.x);
    if (o.kind === 'ellipse') o.angle = data.angle + delta;
    else o.pts = orig.map((q) => spin(q, c, delta));
    return;
  }
  if (o.kind === 'circle') {
    const r = Math.max(4, distance(p, orig[0]));
    o.pts[1] = point(orig[0].x + r, orig[0].y + r);
  } else if (o.kind === 'ellipse') {
    const q = spin(p, orig[0], -(o.angle || 0));
    if (i === 1) o.pts[1].x = orig[0].x + Math.max(4, Math.abs(q.x - orig[0].x));
    else o.pts[1].y = orig[0].y + Math.max(4, Math.abs(q.y - orig[0].y));
  } else if (o.kind === 'rect' && orig.length === 4) {
    const anchor = orig[(i + 2) % 4],
      one = orig[(i + 1) % 4],
      two = orig[(i + 3) % 4],
      delta = point(p.x - anchor.x, p.y - anchor.y);
    const project = (q) => {
      const len = distance(q, anchor) || 1,
        ux = (q.x - anchor.x) / len,
        uy = (q.y - anchor.y) / len,
        t = Math.max(4, delta.x * ux + delta.y * uy);
      return point(anchor.x + t * ux, anchor.y + t * uy);
    };
    const a = project(one),
      b = project(two);
    o.pts[(i + 1) % 4] = a;
    o.pts[(i + 3) % 4] = b;
    o.pts[i] = point(a.x + b.x - anchor.x, a.y + b.y - anchor.y);
  } else o.pts[i] = p;
}
$('board').addEventListener('pointerdown', (e) => {
  if (gesture || e.button !== 0) return;
  e.preventDefault();
  $('ink-palette').hidden = true;
  cancelCandidate();
  const p = local(e);
  const old = snapshot();
  const mode = model.tool;
  const handle = mode === 'select' ? handleAt(p) : undefined;
  if (mode === 'select') {
    const item = handle !== undefined ? page().items.find((o) => o.id === model.selected) : objectAt(p);
    model.selected = item?.id || null;
    render();
    if (!item) return;
    const bb = bounds(item);
    gesture = {
      mode: handle === undefined ? 'move' : 'handle',
      index: handle === 'rotate' ? handle : Number(handle),
      angle: item.angle || 0,
      center: point(bb.x + bb.w / 2, bb.y + bb.h / 2),
      original: item.pts.map((q) => ({ ...q })),
      before: old,
      start: p,
    };
  } else if (mode === 'eraser') {
    const item = objectAt(p);
    if (item) {
      page().items = page().items.filter((o) => o.id !== item.id);
      model.selected = null;
      record(old);
      render();
    }
    return;
  } else {
    model.selected = null;
    renderSelected();
    gesture = { mode, start: p, last: p, before: old, points: [p] };
  }
  gesture.pointer = e.pointerId;
  $('board').setPointerCapture(e.pointerId);
  drawGesture();
});
$('board').addEventListener('pointermove', (e) => {
  if (!gesture || gesture.pointer !== e.pointerId) return;
  const p = local(e);
  gesture.last = p;
  if (gesture.mode === 'pen') {
    gesture.points.push(p);
    drawGesture();
  } else if (gesture.mode === 'geo') drawGesture();
  else {
    moveSelection(p);
    render();
  }
});
$('board').addEventListener('pointerup', (e) => {
  if (!gesture || gesture.pointer !== e.pointerId) return;
  const g = gesture,
    p = local(e);
  if (g.mode === 'pen') {
    g.points.push(p);
    if (g.points.length === 2 && distance(g.points[0], p) < 1) g.points[1] = point(p.x + 0.1, p.y + 0.1);
    page().items.push(stroke(g.points, model.color));
    record(g.before);
  }
  if (g.mode === 'move' || g.mode === 'handle') {
    moveSelection(p);
    record(g.before);
  }
  gesture = null;
  drawGesture();
  if (g.mode === 'geo') convert(box([g.start, p]));
  render();
});
$('board').addEventListener('pointercancel', () => {
  if (!gesture) return;
  const old = JSON.parse(gesture.before);
  model.pages = old.pages;
  model.page = old.page;
  gesture = null;
  drawGesture();
  render();
});
document.querySelectorAll('button[data-tool]').forEach(
  (b) =>
    (b.onclick = () => {
      model.selected = null;
      setTool(b.dataset.tool);
      renderSelected();
      if (model.tool === 'geo') notify('用笔框住一个图形');
    })
);
document.querySelectorAll('[data-filter]').forEach(
  (b) =>
    (b.onclick = () => {
      filter = b.dataset.filter;
      listFiles();
    })
);
$('colors').onclick = () => {
  $('ink-palette').hidden = !$('ink-palette').hidden;
  cancelCandidate();
};
for (const [name, col] of [
  ['墨黑', inkColor],
  ['松绿', '#177a5c'],
  ['蓝色', '#2c6594'],
  ['赭红', '#ad563b'],
]) {
  const b = button(
    '',
    () => {
      model.color = col;
      document.documentElement.style.setProperty('--current', col);
      model.selected = null;
      setTool('pen');
      renderSelected();
    },
    'color-option'
  );
  b.title = name;
  b.setAttribute('aria-label', name);
  const i = document.createElement('i');
  i.style.background = col;
  b.append(i);
  $('swatches').append(b);
}
// Export the lesson lettering alongside the editable strokes in a standard Rnote document.
function lessonLayer(p) {
  if (!p.lesson) return null;
  const root = svg('svg', { xmlns: NS, width: 1200, height: 560, viewBox: '0 0 1200 560' });
  const css = [...document.styleSheets[0].cssRules]
    .filter((r) =>
      ['.lesson-title', '.lesson-ink', '.math-ink', '.letter', '.annotation'].includes(r.selectorText)
    )
    .map((r) => r.cssText)
    .join('\n');
  const style = svg('style', {});
  style.textContent = css;
  root.append(style);
  const lesson = $('lesson').cloneNode(true);
  lesson.removeAttribute('style');
  root.append(lesson);
  const previous = $('figure-notes').cloneNode(true);
  renderNotes(hasNotes(p));
  root.append($('figure-notes').cloneNode(true));
  $('figure-notes').replaceWith(previous);
  return new XMLSerializer().serializeToString(root);
}
function loadDocument(data) {
  if (!data) return;
  model.pages = data.pages;
  model.page = data.page;
  model.selected = null;
  id = model.pages.reduce((max, p) => p.items.reduce((m, o) => Math.max(m, o.id), max), 0);
  undoStack = [];
  redoStack = [];
  setTool('select');
  render();
}
function fileMenu() {
  const body = showModal('板书文件');
  body.append(paragraph('板书保存在这台大屏，可重新打开继续编辑。'));
  const actions = document.createElement('div');
  actions.className = 'pop-actions';
  actions.append(
    button(
      '保存板书',
      async () => {
        try {
          await native('save', { scene: JSON.parse(snapshot()), lessons: model.pages.map(lessonLayer) });
          closeModal();
          notify('已保存随堂板书.rnote');
        } catch (err) {
          report(err);
        }
      },
      'act primary'
    ),
    button('重开已保存板书', async () => {
      try {
        const doc = await native('open');
        if (!doc) {
          notify('还没有已保存的板书');
          return;
        }
        loadDocument(doc);
        closeModal();
        notify('已重开板书');
      } catch (err) {
        report(err);
      }
    })
  );
  body.append(actions);
}

$('doc-menu').onclick = fileMenu;
$('pair').onclick = showPair;
$('library').onclick = () => openDrawer($('drawer').hidden);
$('drawer-close').onclick = () => openDrawer(false);
$('modal-close').onclick = closeModal;
$('modal').addEventListener('click', (e) => {
  if (e.target === $('modal')) closeModal();
});
$('full').onclick = () =>
  native('fullscreen')
    .then((active) => $('full').setAttribute('aria-label', active ? '退出全屏' : '进入全屏'))
    .catch(report);
function switchPage(n) {
  if (n < 0 || n >= model.pages.length) return;
  model.page = n;
  model.selected = null;
  cancelCandidate();
  render();
}
$('prev').onclick = () => switchPage(model.page - 1);
$('next').onclick = () => switchPage(model.page + 1);
$('add-page').onclick = () => {
  const old = snapshot();
  model.pages.push({ lesson: false, items: [] });
  switchPage(model.pages.length - 1);
  record(old);
  render();
};
$('smaller').onclick = () => {
  model.zoom = Math.max(0.75, model.zoom - 0.25);
  render();
};
$('larger').onclick = () => {
  model.zoom = Math.min(1.5, model.zoom + 0.25);
  render();
};
$('undo').onclick = () => restore(undoStack, redoStack);
$('redo').onclick = () => restore(redoStack, undoStack);
// End a stationary touch on a button directly, including the first tap after a pen gesture.
let buttonTouch = null;
document.addEventListener(
  'touchstart',
  (e) => {
    const target = e.target.closest?.('button');
    const t = e.touches[0];
    buttonTouch =
      target && !target.disabled && e.touches.length === 1
        ? { target, id: t.identifier, x: t.clientX, y: t.clientY }
        : null;
  },
  { passive: true }
);
document.addEventListener(
  'touchcancel',
  () => {
    buttonTouch = null;
  },
  { passive: true }
);
document.addEventListener(
  'touchend',
  (e) => {
    const saved = buttonTouch;
    buttonTouch = null;
    if (!saved || e.touches.length || !e.cancelable) return;
    const t = Array.from(e.changedTouches).find((x) => x.identifier === saved.id);
    if (!t || Math.hypot(t.clientX - saved.x, t.clientY - saved.y) > 12) return;
    if (document.elementFromPoint(t.clientX, t.clientY)?.closest('button') !== saved.target) return;
    e.preventDefault();
    saved.target.focus({ preventScroll: true });
    saved.target.click();
  },
  { passive: false }
);
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    cancelCandidate();
    closeModal();
    openDrawer(false);
    $('ink-palette').hidden = true;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    e.preventDefault();
    if (e.shiftKey) $('redo').click();
    else $('undo').click();
  }
});
listFiles();
setTool('pen');
render();
native('open').then(loadDocument).catch(report);
refreshClassroom();
setInterval(refreshClassroom, 700);
new ResizeObserver(renderSelected).observe($('paper'));
