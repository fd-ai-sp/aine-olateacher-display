'use strict';
// The presentation uses document coordinates. Native I/O runs in the Windows host.
// OlaTeacher uses Lucide action and file icons. See LUCIDE-LICENSE.
const icons = {
  components:
    '<path d="m5.5 2 4.1 7H1.4z"/><rect x="13" y="3" width="8" height="8" rx="1.4"/><circle cx="6" cy="17" r="4"/><path d="m16.5 13 4.4 4.3-4.4 4.2-4.4-4.2z"/>',
  search: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4.5 4.5"/>',
  monitor: '<rect x="2" y="3" width="20" height="15" rx="2"></rect><path d="m7 22 1-4m9 4-1-4"></path>',
  check: '<path d="m4 12 5 5L20 6"></path>',
  menu: '<path d="m6 9 6 6 6-6"></path>',
  folder:
    '<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"></path>',
  restore: '<path d="M7.2 3.6h13.2v13.2"/><path d="M3.6 7.2h13.2v13.2H3.6z"/>',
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
  cancelPlacement();
  if (!from.length) return;
  to.push(snapshot());
  const saved = JSON.parse(from.pop());
  model.pages = saved.pages;
  model.page = saved.page;
  model.selected = null;
  cancelCandidate();
  render();
}
const schoolByKey = new Map(schoolFigures.map((item) => [item.key, item]));
const shapeNames = {
  line: '线段', triangle: '三角形', rect: '矩形', polygon: '多边形', circle: '圆', ellipse: '椭圆',
  ...Object.fromEntries(schoolFigures.map((item) => [item.key, item.name])),
};
function framedSchool(kind) {
  const item = schoolByKey.get(kind);
  return item && !item.polygon && kind !== 'polyline';
}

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
let peers = [], sourceId = localStorage.getItem('classroom.source') || '', pendingSignature = '';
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
    const changed = state.revision !== lastRevision;
    const nextPeers = state.peers || [];
    const rosterChanged = JSON.stringify(peers) !== JSON.stringify(nextPeers);
    peers = nextPeers;
    if (changed) {
      const files = await native('files');
      resources.splice(0, resources.length, ...files);
      if (lastRevision !== null) notify('收到新的课堂资料');
      lastRevision = state.revision;
    }
    if (changed || rosterChanged) listFiles();
    const pending = Array.isArray(state.pending) ? state.pending : [];
    const signature = JSON.stringify(pending);
    if (currentPair) {
      if (currentPair.signature !== signature) renderApprovals(currentPair, pending, signature);
      if (currentPair.tab === 'qr' && Date.now() >= currentPair.refreshAt) await renderInvite(currentPair);
    } else if (pending.length && signature !== pendingSignature) notify('有电脑请求配对，请打开课堂连接');
    pendingSignature = signature;
  } catch (err) {
    if (lastRevision === null) report(err);
  } finally {
    polling = false;
  }
}

// Keys mirror ShapeBuilderType in rnote-compose. Classroom shortcuts reuse those primitive shapes.
const families = { basic: '基础图形', curves: '曲线构造', axes: '坐标网格', plane: '平面几何', solid: '立体几何' };
const catalogItems = [
  {
    key: 'line',
    name: '线段',
    group: 'basic',
    terms: '线段 line',
    pts: [
      [13, 48],
      [87, 14],
    ],
  },
  {
    key: 'arrow',
    name: '箭头',
    group: 'basic',
    terms: '方向 arrow',
    pts: [
      [12, 48],
      [86, 15],
    ],
  },
  {
    key: 'rectangle',
    name: '矩形',
    group: 'basic',
    terms: '长方形 rectangle',
    pts: [
      [15, 12],
      [85, 12],
      [85, 51],
      [15, 51],
    ],
  },
  {
    key: 'ellipse',
    name: '椭圆',
    group: 'basic',
    terms: 'ellipse',
    pts: [
      [12, 10],
      [88, 53],
    ],
  },
  {
    key: 'polyline',
    name: '折线',
    group: 'basic',
    terms: '多段线 polyline',
    pts: [
      [10, 48],
      [31, 18],
      [62, 43],
      [88, 10],
    ],
  },
  {
    key: 'polygon',
    name: '多边形',
    group: 'basic',
    terms: '五边形 polygon',
    pts: [
      [11, 35],
      [35, 10],
      [72, 13],
      [89, 38],
      [51, 55],
    ],
  },
  {
    key: 'foci_ellipse',
    name: '焦点椭圆',
    group: 'curves',
    terms: '双焦点 椭圆 foci ellipse',
    pts: [
      [23, 32],
      [77, 32],
      [55, 10],
    ],
  },
  {
    key: 'quadbez',
    name: '二次贝塞尔',
    group: 'curves',
    terms: '二阶 贝塞尔曲线 bezier quadratic',
    pts: [
      [9, 50],
      [45, 1],
      [90, 42],
    ],
  },
  {
    key: 'cubbez',
    name: '三次贝塞尔',
    group: 'curves',
    terms: '三阶 贝塞尔曲线 bezier cubic',
    pts: [
      [8, 44],
      [34, 0],
      [64, 63],
      [91, 15],
    ],
  },
  { key: 'grid', name: '网格', group: 'axes', terms: '方格 格子 grid' },
  { key: 'coord_system_2d', name: '二维坐标系', group: 'axes', terms: '平面 直角 坐标轴 二维 2d xy' },
  {
    key: 'quadrant_coord_system_2d',
    name: '单象限坐标系',
    group: 'axes',
    terms: '第一象限 二维直角 coordinate 2d quadrant',
  },
  { key: 'coord_system_3d', name: '三维坐标系', group: 'axes', terms: '空间 三维立体 坐标轴 3d xyz' },
];
const classroomPresets = [
  {
    key: 'triangle',
    name: '三角形',
    builder: 'polygon',
    pts: [
      [50, 7],
      [89, 54],
      [11, 54],
    ],
  },
  {
    key: 'circle',
    name: '圆',
    builder: 'ellipse',
    pts: [
      [28, 9],
      [72, 53],
    ],
  },
  {
    key: 'square',
    name: '正方形',
    builder: 'rectangle',
    pts: [
      [28, 9],
      [72, 9],
      [72, 53],
      [28, 53],
    ],
  },
];
// Keep the original construction tools and pinned shortcuts at their established locations.
catalogItems.push(...classroomPresets.filter((p) => p.key !== 'square').map((p) => ({ ...p, group: 'plane' })));
const firstSolids = ['cube', 'cuboid', 'cylinder', 'cone', 'sphere', 'hemisphere', 'conical_frustum'];
for (const key of firstSolids) catalogItems.push(schoolByKey.get(key));
catalogItems.push(...schoolFigures.filter((item) => item.key !== 'polyline' && !firstSolids.includes(item.key)));
const catalogByKey = new Map([...classroomPresets, ...catalogItems].map((c) => [c.key, c]));

function ellipseFromFoci(pts) {
  const [a, b, p] = pts,
    center = point((a.x + b.x) / 2, (a.y + b.y) / 2);
  const focalDistance = distance(a, b) / 2;
  const rx = Math.max(focalDistance + 0.05, (distance(a, p) + distance(b, p)) / 2);
  return {
    center,
    rx,
    ry: Math.max(0.2, Math.sqrt(Math.max(0, rx * rx - focalDistance * focalDistance))),
    angle: Math.atan2(b.y - a.y, b.x - a.x),
  };
}
function arrowPath(a, b) {
  const len = distance(a, b) || 1,
    ux = (b.x - a.x) / len,
    uy = (b.y - a.y) / len;
  const head = Math.min(len * 0.26, Math.max(8, len * 0.16));
  const u = point(b.x - head * ux + head * 0.55 * uy, b.y - head * uy - head * 0.55 * ux);
  const v = point(b.x - head * ux - head * 0.55 * uy, b.y - head * uy + head * 0.55 * ux);
  return pathData([a, b]) + ' ' + pathData([u, b, v]);
}
function curvePath(key, pts) {
  const coords = pts.map((p) => p.x + ' ' + p.y);
  return 'M' + coords[0] + (key === 'quadbez' ? ' Q' : ' C') + coords.slice(1).join(' ');
}
function figureGlyph(item, compact = false) {
  const pic = svg('svg', {
    viewBox: '0 0 100 64',
    'aria-hidden': 'true',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': compact ? 5 : 3,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  });
  const pts = (item.pts || []).map(([x, y]) => point(x, y));
  const addPath = (d, extra = {}) => pic.append(svg('path', { d, ...extra }));
  const pin = (p) =>
    pic.append(
      svg('circle', { cx: p.x, cy: p.y, r: 3, fill: '#fffef8', stroke: 'currentColor', 'stroke-width': 1.9 })
    );
  const guide = (d) => addPath(d, { 'stroke-width': 1.7, 'stroke-dasharray': '3 4', opacity: 0.56 });
  const template = schoolByKey.get(item.key);
  if (template && item.key !== 'polyline' && !(item.key === 'square' && compact)) {
    const w = Math.min(79, 47 * template.aspect);
    const h = w / template.aspect;
    const project = ([x, y]) => point((100 - w) / 2 + w * x, (64 - h) / 2 + h * y);
    if (item.key === 'point') {
      pic.append(svg('circle', { cx: 50, cy: 32, r: 4, fill: 'currentColor' }));
    } else {
      const fill = template.polygon ? { fill: 'currentColor', 'fill-opacity': 0.055 } : {};
      template.variants[0].forEach((line) => addPath(pathData(line.map(project)), fill));
    }
    return pic;
  }
  switch (item.key) {
    case 'ellipse':
    case 'circle': {
      const [a, b] = pts;
      pic.append(
        svg('ellipse', {
          cx: (a.x + b.x) / 2,
          cy: (a.y + b.y) / 2,
          rx: (b.x - a.x) / 2,
          ry: (b.y - a.y) / 2,
          fill: 'currentColor',
          'fill-opacity': 0.055,
        })
      );
      break;
    }
    case 'foci_ellipse': {
      const f = ellipseFromFoci(pts);
      pic.append(
        svg('ellipse', {
          cx: f.center.x,
          cy: f.center.y,
          rx: f.rx,
          ry: f.ry,
          fill: 'currentColor',
          'fill-opacity': 0.04,
        })
      );
      guide(pathData([pts[0], pts[2], pts[1]]));
      pin(pts[0]);
      pin(pts[1]);
      break;
    }
    case 'quadbez':
    case 'cubbez':
      guide(pathData(item.key === 'quadbez' ? pts : pts.slice(0, 2)));
      if (item.key === 'cubbez') guide(pathData(pts.slice(2)));
      addPath(curvePath(item.key, pts));
      pts.slice(1, -1).forEach(pin);
      break;
    case 'arrow':
      addPath(arrowPath(pts[0], pts[1]));
      break;
    case 'grid':
    case 'coord_system_2d':
    case 'quadrant_coord_system_2d':
    case 'coord_system_3d': {
      const d = frameTemplates[item.key].map((line) => pathData(line.map(([x, y]) => point(x, y)))).join(' ');
      addPath(d, { 'stroke-width': item.key === 'grid' ? 2.1 : 2.8 });
      if (item.key !== 'grid') pin(item.key === 'quadrant_coord_system_2d' ? point(18, 52) : point(50, 32));
      break;
    }
    default: {
      const closed = ['rectangle', 'polygon', 'triangle', 'square'].includes(item.key);
      addPath(
        pathData(pts) + (closed ? ' Z' : ''),
        closed ? { fill: 'currentColor', 'fill-opacity': 0.055 } : {}
      );
      if (!compact && ['polyline', 'line'].includes(item.key)) pts.forEach(pin);
    }
  }
  return pic;
}
let catalogGroup = 'all',
  placementKey = null,
  cardPress = null;
function renderCatalog() {
  const query = $('catalog-search').value.trim().toLocaleLowerCase(),
    list = $('catalog-list');
  list.replaceChildren();
  for (const [key, title] of Object.entries(families)) {
    if (catalogGroup !== 'all' && key !== catalogGroup) continue;
    const items = catalogItems.filter((item) => {
      const basicPlane = catalogGroup === 'plane' && item.group === 'basic' && item.key !== 'arrow';
      return (item.group === key || basicPlane) && [item.name,item.key,item.terms].join(' ').toLocaleLowerCase().includes(query);
    });
    if (!items.length) continue;
    const section = document.createElement('section');
    section.className = 'catalog-section ' + key;
    const heading = document.createElement('h3');
    heading.textContent = title;
    section.append(heading);
    const grid = document.createElement('div');
    grid.className = 'catalog-grid';
    for (const item of items) {
      const card = button('', () => pickComponent(item), 'component-card');
      card.dataset.component = item.key;
      const label = document.createElement('span');
      label.textContent = item.name;
      card.append(figureGlyph(item), label);
      grid.append(card);
    }
    section.append(grid);
    list.append(section);
  }
  if (!list.children.length) {
    const empty = document.createElement('p');
    empty.className = 'component-empty';
    empty.textContent = '没有匹配的组件，试试其他名称或分类。';
    list.append(empty);
  }
  document
    .querySelectorAll('[data-group]')
    .forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.group === catalogGroup)));
  list.scrollTop = 0;
}
function openCatalog(open) {
  if (open) {
    openDrawer(false);
    cancelPlacement();
    cancelCandidate();
    $('ink-palette').hidden = true;
  }
  $('catalog').hidden = !open;
  $('workspace').classList.toggle('catalog-open', open);
  $('component-library').setAttribute('aria-expanded', String(open));
  if (open) renderCatalog();
}
function clearPlacement() {
  cardPress = null;
  if (gesture?.mode === 'component') {
    const { pointer } = gesture;
    gesture = null;
    if ($('board').hasPointerCapture(pointer)) $('board').releasePointerCapture(pointer);
  }
  if (placementKey) $('gesture').replaceChildren();
  placementKey = null;
  $('placement').hidden = true;
  $('workspace').classList.remove('dragging-component');
}
function cancelPlacement() {
  clearPlacement();
  if (model.tool === 'component') setTool('select');
}
function pickComponent(item) {
  openCatalog(false);
  $('notice').hidden = true;
  setTool('component');
  placementKey = item.key;
  model.selected = null;
  renderSelected();
  $('placement-name').textContent = item.name;
  $('placement').hidden = false;
  $('board').focus({ preventScroll: true });
}
function rectanglePoints(v) {
  return [point(v.x, v.y), point(v.x + v.w, v.y), point(v.x + v.w, v.y + v.h), point(v.x, v.y + v.h)];
}
function placedGeometry(item, start, end, zoom) {
  const template = schoolByKey.get(item.key);
  if (template && item.key !== 'polyline') {
    const dragged = distance(start, end) * zoom > 8;
    let w = Math.min(155, 115 * template.aspect);
    if (dragged) {
      const dx = Math.abs(end.x - start.x), dy = Math.abs(end.y - start.y);
      w = Math.max(10, dx < 4 || dy < 4 ? Math.max(dx, dy * template.aspect) : Math.min(dx, dy * template.aspect));
    }
    if (item.key === 'point') w = 4.5;
    const h = w / template.aspect;
    const x = dragged ? start.x - (end.x < start.x ? w : 0) : start.x - w / 2;
    const y = dragged ? start.y - (end.y < start.y ? h : 0) : start.y - h / 2;
    const pts = template.polygon
      ? template.variants[0][0].slice(0, -1).map(([u, v]) => point(x + w * u, y + h * v))
      : rectanglePoints({ x, y, w, h });
    return { kind: item.key, pts };
  }
  const dragged = distance(start, end) * zoom > 8,
    square = item.key === 'circle';
  const width = square ? 112 : 155,
    height = square ? 112 : 100;
  let v = dragged
    ? box([start, end])
    : { x: start.x - width / 2, y: start.y - height / 2, w: width, h: height };
  if (dragged && square) {
    const side = Math.max(8, Math.max(v.w, v.h));
    v = {
      x: end.x >= start.x ? start.x : start.x - side,
      y: end.y >= start.y ? start.y : start.y - side,
      w: side,
      h: side,
    };
  }
  const kind = item.key === 'rectangle' ? 'rect' : item.key;
  if (dragged && ['line', 'arrow'].includes(kind)) return { kind, pts: [start, end] };
  v = { ...v, w: Math.max(10, v.w), h: Math.max(10, v.h) };
  if (kind === 'ellipse' || kind === 'circle')
    return { kind, pts: [point(v.x + v.w / 2, v.y + v.h / 2), point(v.x + v.w, v.y + v.h)] };
  if (kind === 'rect' || item.group === 'axes') return { kind, pts: rectanglePoints(v) };
  const pts = item.pts.map(([x, y]) => point(x, y));
  const b = box(pts),
    sx = v.w / (b.w || 1),
    sy = v.h / (b.h || 1);
  if (kind === 'foci_ellipse') {
    const c = point(v.x + v.w / 2, v.y + v.h / 2),
      rx = Math.max(v.w, v.h) / 2,
      ry = Math.min(v.w, v.h) / 2;
    const f = Math.sqrt(Math.max(0, rx * rx - ry * ry));
    const vertical = v.h > v.w;
    return {
      kind,
      pts: [
        point(c.x - (vertical ? 0 : f), c.y - (vertical ? f : 0)),
        point(c.x + (vertical ? 0 : f), c.y + (vertical ? f : 0)),
        point(c.x + (vertical ? ry : 0), c.y - (vertical ? 0 : ry)),
      ],
    };
  }
  return { kind, pts: pts.map((p) => point(v.x + (p.x - b.x) * sx, v.y + (p.y - b.y) * sy)) };
}
function placedItem(g, end) {
  const item = catalogByKey.get(g.key),
    scale = $('world').getScreenCTM()?.a || 1;
  // A palette drag carries a default-sized shape. A drag started on the board sizes it.
  return {
    type: 'shape',
    ...placedGeometry(item, g.fromCatalog ? end : g.start, end, scale),
    color: model.color,
  };
}
function previewComponent(g, end) {
  const layer = $('gesture');
  layer.replaceChildren();
  if (!end) return;
  const ghost = objNode(placedItem(g, end));
  ghost.removeAttribute('data-object');
  ghost.setAttribute('opacity', '.6');
  layer.append(ghost);
}
function overBoard(event) {
  return $('board').contains(document.elementFromPoint(event.clientX, event.clientY));
}

// Keep ordinary clicks and vertical catalog scrolling until a drag is established.
// Capture on the board so the same pen, touch or mouse continues after the sheet closes.
$('catalog').addEventListener('pointerdown', (event) => {
  const card = event.target.closest('[data-component], [data-preset]');
  if (!card || !event.isPrimary || event.button !== 0 || gesture) return;
  cardPress = {
    pointer: event.pointerId,
    key: card.dataset.component || card.dataset.preset,
    x: event.clientX,
    y: event.clientY,
    scroll: card.closest('.catalog-scroll'),
  };
});
document.addEventListener(
  'pointermove',
  (event) => {
    if (gesture?.fromCatalog && gesture.pointer === event.pointerId) {
      // WebView2 can drop capture when the source button is hidden. Keep tracking the
      // original pointer across the document, including the header and the toolbar.
      if (!event.buttons) {
        openCatalog(true);
      } else {
        gesture.last = overBoard(event) ? local(event) : null;
        drawGesture();
      }
      event.stopPropagation();
      return;
    }
    if (cardPress?.pointer !== event.pointerId) return;
    const { x, y, key, scroll } = cardPress;
    const dx = event.clientX - x,
      dy = event.clientY - y;
    if (Math.hypot(dx, dy) < 8) return;
    if (
      event.pointerType === 'touch' &&
      scroll &&
      scroll.scrollHeight > scroll.clientHeight &&
      Math.abs(dy) > Math.abs(dx)
    )
      return;
    cardPress = null;
    buttonTouch = null;
    pickComponent(catalogByKey.get(key));
    $('board').setPointerCapture(event.pointerId);
    $('workspace').classList.add('dragging-component');
    gesture = {
      mode: 'component',
      key,
      fromCatalog: true,
      pointer: event.pointerId,
      last: overBoard(event) ? local(event) : null,
      before: snapshot(),
    };
    drawGesture();
  },
  true
);
for (const type of ['pointerup', 'pointercancel']) {
  document.addEventListener(
    type,
    (event) => {
      if (cardPress?.pointer === event.pointerId) cardPress = null;
      if (gesture?.fromCatalog && gesture.pointer === event.pointerId) {
        event.stopPropagation();
        if (type === 'pointercancel') openCatalog(true);
        else finishBoardGesture(event);
      }
    },
    true
  );
}
window.addEventListener('blur', () => {
  cardPress = null;
  if (gesture?.fromCatalog) openCatalog(true);
});

function framePath(item) {
  const [a, b, , d] = item.pts;
  const template = schoolByKey.get(item.kind);
  const paths = template ? template.variants[item.variant || 0] : frameTemplates[item.kind];
  const project = ([x, y]) => {
    if (!template) { x /= 100; y /= 64; }
    return point(a.x + (b.x-a.x)*x + (d.x-a.x)*y, a.y + (b.y-a.y)*x + (d.y-a.y)*y);
  };
  return paths.map((line) => pathData(line.map(project))).join(' ');
}
document.querySelectorAll('[data-group]').forEach(
  (b) =>
    (b.onclick = () => {
      catalogGroup = b.dataset.group;
      renderCatalog();
    })
);
$('catalog-search').addEventListener('input', renderCatalog);
$('component-library').onclick = () => openCatalog($('catalog').hidden);
$('catalog-close').onclick = () => {
  openCatalog(false);
  $('component-library').focus();
};
$('placement-cancel').onclick = () => {
  cancelPlacement();
  $('component-library').focus();
};
for (const item of classroomPresets) {
  const b = button('', () => pickComponent(item), 'quick-figure');
  b.dataset.preset = item.key;
  b.append(figureGlyph(item, true), document.createTextNode(item.name));
  $('quick-figures').append(b);
}

function openDrawer(open) {
  if (open) {
    openCatalog(false);
    cancelPlacement();
  }
  if (!open) setSourcesOpen(false);
  $('drawer').hidden = !open;
  $('workspace').classList.toggle('drawer-open', open);
  $('library').setAttribute('aria-expanded', String(open));
  $('ink-palette').hidden = true;
}
function showModal(title) {
  if ($('modal').hidden) previousFocus = document.activeElement;
  currentPair = null;
  $('modal').classList.remove('pair-layer');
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

function setSourcesOpen(open) {
  $('source-options').hidden = !open;
  $('source-toggle').setAttribute('aria-expanded', String(open));
}
$('source-toggle').onclick = () => setSourcesOpen($('source-options').hidden);
$('drawer').addEventListener('keydown', e => {
  if (e.key === 'Escape' && !$('source-options').hidden) {
    e.stopPropagation(); setSourcesOpen(false); $('source-toggle').focus();
  }
});
document.addEventListener('pointerdown', e => {
  if (!e.target.closest('#source-options,#source-toggle')) setSourcesOpen(false);
});

function renderSources() {
  const sources = new Map(peers.map(p => [p.id, { ...p, online: true }]));
  for (const file of resources) {
    const id = file.senderId || file.sender;
    if (!sources.has(id)) sources.set(id, { id, name: file.sender, online: false });
  }
  // The initial paint runs before native receipts arrive. Keep the remembered source through that empty paint.
  if (sources.size && !sources.has(sourceId)) sourceId = sources.keys().next().value;
  const selected = sources.get(sourceId);
  $('peer-count').textContent = peers.length + ' 台 PC 已连接';
  $('source-toggle').disabled = !selected;
  $('source-toggle').firstElementChild.textContent = selected?.name || '暂无连接用户';
  const options = $('source-options');
  const focused = options.contains(document.activeElement) ? document.activeElement.dataset.sourceId : null;
  const rows = [...sources.values()].sort((a,b) =>
    Number(b.id === sourceId) - Number(a.id === sourceId) || a.name.localeCompare(b.name, 'zh-CN'));
  options.replaceChildren();
  for (const source of rows) {
    const row = button('', () => {
      sourceId = source.id; localStorage.setItem('classroom.source', sourceId);
      setSourcesOpen(false); listFiles(); $('source-toggle').focus();
    }, 'source-row');
    row.dataset.sourceId = source.id;
    const checked = source.id === sourceId;
    row.setAttribute('aria-pressed', String(checked));
    const check = document.createElement('span');
    check.className = 'source-check'; if (checked) check.innerHTML = svgIcon('check');
    const label = document.createElement('span'), name = document.createElement('strong'), detail = document.createElement('small');
    label.className = 'source-name'; detail.className = 'source-detail';
    const [teacher, device] = source.name.split(' · ');
    name.textContent = teacher; detail.textContent = device || '欧拉老师 PC';
    label.append(name,detail);
    const status = document.createElement('span');
    status.className = 'source-status' + (source.online ? ' online' : '');
    status.textContent = source.online ? '在线' : '离线';
    row.append(check,label,status); options.append(row);
    if (source.id === focused) row.focus({preventScroll:true});
  }
}
function listFiles() {
  renderSources();
  document.querySelector('#library .pill-count').textContent = resources.length;
  const list = $('file-list');
  list.replaceChildren();
  document
    .querySelectorAll('[data-filter]')
    .forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.filter === filter)));
  const matches = resources.filter(f => (f.senderId || f.sender) === sourceId && (filter === 'all' || f.type === filter));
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
    meta.textContent = f.sender.split(' · ')[0] + ' · ' + receivedTime(f.savedAt);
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
function renderApprovals(view, pending, signature) {
  view.signature = signature;
  view.requests.replaceChildren();
  for (const req of pending) {
    const row = document.createElement('div'), name = document.createElement('strong'), actions = document.createElement('div');
    row.className = 'pair-request'; actions.className = 'pop-actions';
    name.textContent = req.name + ' 请求配对';
    for (const [label,allow] of [['拒绝',false],['允许配对',true]]) {
      actions.append(button(label, async () => {
        for (const b of actions.children) b.disabled = true;
        try { await native('decide', {id:req.id, allow}); row.remove(); notify(allow ? '已允许配对' : '已拒绝配对'); }
        catch(err) { report(err); view.signature = null; }
      }, allow ? 'act primary' : 'act'));
    }
    row.append(name,actions); view.requests.append(row);
  }
}

async function renderInvite(view) {
  view.refreshAt = Date.now() + 5000;
  try {
    const qr = await native('invitation');
    if (currentPair !== view || view.tab !== 'qr' || view.qrId === qr.id) return;
    const tile = svg('svg', {viewBox:'0 0 ' + qr.size + ' ' + qr.size, class:'qr-tile', role:'img', 'aria-label':'白板连接二维码', 'shape-rendering':'crispEdges'});
    tile.append(svg('path', {d:qr.path, fill:'#000'}));
    const caption = paragraph('用欧拉老师移动端扫码'); caption.className = 'scan-caption';
    view.content.replaceChildren(tile,caption);
    view.qrId = qr.id;
  } catch(err) {
    if (currentPair === view && view.tab === 'qr') { view.qrId = ''; view.content.replaceChildren(paragraph(err.message)); }
  }
}
async function showPair() {
  const body = showModal('课堂连接');
  $('modal').classList.add('pair-layer');
  const view = { tab:'qr', qrId:'', refreshAt:Infinity, signature:null, requests:document.createElement('div'), content:document.createElement('div') };
  currentPair = view;
  try {
    const info = await native('connection');
    if (currentPair !== view) return;
    const room = document.createElement('div'), roomName = document.createElement('span');
    room.className = 'pair-room'; room.innerHTML = svgIcon('monitor'); roomName.textContent = info.name; room.append(roomName);
    const tabs = document.createElement('div'); tabs.className = 'pair-tabs'; tabs.setAttribute('aria-label','连接方式');
    view.requests.className = 'pair-requests';
    const change = tab => {
      view.tab = tab; view.qrId = '';
      for (const b of tabs.children) b.setAttribute('aria-pressed',String(b.dataset.tab === tab));
      view.content.replaceChildren();
      if (tab === 'qr') { void renderInvite(view); return; }
      const dl = document.createElement('dl');
      const field = (label,value) => {
        const dt=document.createElement('dt'),dd=document.createElement('dd');
        dt.textContent=label; dd.textContent=value; dl.append(dt,dd); return dd;
      };
      field('局域网地址',info.addresses.join(' / ') || '请连接教室局域网');
      field('证书指纹',info.fingerprint);
      const code = field('配对短码',''); code.className='pair-code';
      const issue = button('获取配对码', async () => {
        try { const n=await native('code'); code.textContent=n.slice(0,3)+' '+n.slice(3); } catch(err) { report(err); }
      },'act primary');
      view.content.append(dl,paragraph('在欧拉老师 PC 点「发送到大屏」，核对屏名和指纹后输入六位短码。'),issue);
    };
    for (const [tab,label] of [['qr','扫码连接'],['manual','手动配对']]) {
      const b=button(label,()=>change(tab)); b.dataset.tab=tab; tabs.append(b);
    }
    body.append(room,tabs,view.content,view.requests);
    change('qr'); void refreshClassroom();
  } catch (err) {
    if (currentPair === view) body.replaceChildren(paragraph(err.message));
  }
}

function setTool(tool) {
  if (tool !== 'component') clearPlacement();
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
  if (item.kind === 'foci_ellipse') {
    const { center, rx, ry, angle } = ellipseFromFoci(item.pts);
    const w = Math.hypot(rx * Math.cos(angle), ry * Math.sin(angle)),
      h = Math.hypot(rx * Math.sin(angle), ry * Math.cos(angle));
    return { x: center.x - w, y: center.y - h, w: 2 * w, h: 2 * h };
  }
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
  } else if (item.kind === 'foci_ellipse') {
    const f = ellipseFromFoci(p);
    el = svg('ellipse', {
      cx: f.center.x,
      cy: f.center.y,
      rx: f.rx,
      ry: f.ry,
      fill: 'none',
      transform: 'rotate(' + (f.angle * 180) / Math.PI + ' ' + f.center.x + ' ' + f.center.y + ')',
    });
  } else if (item.kind === 'arrow') {
    el = svg('path', { d: arrowPath(a, b), fill: 'none' });
  } else if (item.kind === 'quadbez' || item.kind === 'cubbez') {
    el = svg('path', { d: curvePath(item.kind, p), fill: 'none' });
  } else if (framedSchool(item.kind) || catalogByKey.get(item.kind)?.group === 'axes') {
    el = svg('path', { d: framePath(item), fill: item.kind === 'point' ? item.color : 'none' });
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
    el = svg('path', {
      d: pathData(p) + (schoolByKey.get(item.kind)?.polygon || ['triangle', 'polygon'].includes(item.kind) ? 'Z' : ''),
      fill: 'none',
    });
  }
  if (item.type !== 'image') {
    el.setAttribute('stroke', item.color);
    el.setAttribute('stroke-width', item.kind === 'grid' ? '2.3' : '4.1');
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
  if (['quadbez', 'cubbez', 'foci_ellipse'].includes(o.kind)) {
    const p = o.pts,
      guide =
        o.kind === 'cubbez'
          ? pathData(p.slice(0, 2)) + ' ' + pathData(p.slice(2))
          : o.kind === 'foci_ellipse'
            ? pathData([p[0], p[2], p[1]])
            : pathData(p);
    g.append(
      svg('path', {
        d: guide,
        fill: 'none',
        stroke: '#4c956e',
        'stroke-width': 1.4,
        'stroke-dasharray': '4 5',
        'pointer-events': 'none',
      })
    );
  }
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
    cur.items.some((o) => o.kind?.endsWith('triangle') && tri.every((v) => o.pts.some((p) => distance(v, p) < 9)))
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
function applyFit(fit) {
  if (!pending) return;
  const { sourceIds, color } = pending;
  const old = snapshot();
  const obj = shape(fit.kind, fit.pts, color);
  if (fit.angle) obj.angle = fit.angle;
  if (fit.variant) obj.variant = fit.variant;
  page().items = page().items.filter((o) => !sourceIds.includes(o.id));
  page().items.push(obj);
  model.selected = obj.id;
  setTool('select');
  record(old);
  render();
  notify('已转为' + shapeNames[fit.kind]);
}
async function convert(region) {
  cancelCandidate();
  const state = snapshot(),
    tool = model.tool,
    items = page().items;
  const inks = items.filter((o) => o.type === 'ink' && o.pts.every((p) => inBox(p, region, 7)));
  const request = { sourceIds: inks.map((o) => o.id), color: inks[0]?.color || inkColor };
  pending = request;
  let fit = null;
  try {
    if (inks.length) {
      fit = await native('fitInk', { strokes: inks.map((o) => o.pts.map((p) => [p.x, p.y])) });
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
    if (pending !== request || state !== snapshot() || model.tool !== tool) return;
    if (!fit) {
      cancelCandidate();
      notify('未找到明确图形，可缩小选区再试');
      return;
    }
    if (!fit.candidates) {
      applyFit(fit);
      return;
    }
    const ac = $('candidate-actions');
    ac.replaceChildren(
      ...fit.candidates.map((candidate, i) =>
        button(shapeNames[candidate.kind], () => applyFit(candidate), i === 0 ? 'act primary' : 'act')
      ),
      button('保留原样', cancelCandidate)
    );
    $('candidates').hidden = false;
  } catch (err) {
    if (pending === request) {
      cancelCandidate();
      report(err);
    }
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
  if (gesture.mode === 'component') {
    previewComponent(gesture, gesture.last);
  } else if (gesture.mode === 'geo') {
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
  } else if (schoolByKey.get(o.kind)?.polygon || ['sphere','hemisphere','cube','annulus','semicircle','point'].includes(o.kind) || o.kind?.endsWith('_angle')) {
    // Resize about the opposite vertex without changing equal sides, angles or a sphere's aspect.
    const anchor = orig[(i + Math.floor(orig.length/2)) % orig.length];
    const factor = Math.max(0.08, distance(anchor,p) / (distance(anchor,orig[i]) || 1));
    o.pts = orig.map((v) => point(anchor.x+(v.x-anchor.x)*factor, anchor.y+(v.y-anchor.y)*factor));
  } else if ((o.kind === 'rect' || framedSchool(o.kind) || catalogByKey.get(o.kind)?.group === 'axes') && orig.length === 4) {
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
  if (gesture || cardPress || !e.isPrimary || e.button !== 0) return;
  e.preventDefault();
  $('ink-palette').hidden = true;
  cancelCandidate();
  const p = local(e);
  const old = snapshot();
  const mode = model.tool;
  const handle = mode === 'select' ? handleAt(p) : undefined;
  if (mode === 'component' && placementKey) {
    gesture = { mode, key: placementKey, start: p, last: p, before: old };
  } else if (mode === 'select') {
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
$('board').addEventListener('pointerleave', () => {
  if (placementKey && !gesture) $('gesture').replaceChildren();
});
$('board').addEventListener('pointermove', (e) => {
  if (!gesture) {
    if (placementKey && e.isPrimary && !e.buttons) {
      const p = local(e);
      previewComponent({ key: placementKey, start: p }, p);
    }
    return;
  }
  if (gesture.pointer !== e.pointerId) return;
  const p = local(e);
  gesture.last = gesture.fromCatalog && !overBoard(e) ? null : p;
  if (gesture.mode === 'pen') {
    gesture.points.push(p);
    drawGesture();
  } else if (gesture.mode === 'geo' || gesture.mode === 'component') drawGesture();
  else {
    moveSelection(p);
    render();
  }
});
function finishBoardGesture(e) {
  if (!gesture || gesture.pointer !== e.pointerId) return;
  const g = gesture,
    p = local(e);
  if (g.mode === 'component') {
    if (g.fromCatalog && !overBoard(e)) {
      openCatalog(true);
      return;
    }
    const item = placedItem(g, p);
    item.id = ++id;
    page().items.push(item);
    model.selected = item.id;
    setTool('select');
    record(g.before);
    notify('已放置' + catalogByKey.get(g.key).name);
  }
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
}
$('board').addEventListener('pointerup', finishBoardGesture);
$('board').addEventListener('pointercancel', (e) => {
  if (!gesture || gesture.pointer !== e.pointerId) return;
  if (gesture.fromCatalog) {
    openCatalog(true);
    return;
  }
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
  cancelPlacement();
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
window.classroomWindowState = (expanded) => {
  const button = $('full');
  const label = expanded ? '还原窗口' : '最大化窗口';
  button.title = label;
  button.setAttribute('aria-label', label);
  button.innerHTML = svgIcon(expanded ? 'restore' : 'fullscreen');
};
$('full').onclick = () => native('toggleMaximize').catch(report);
function switchPage(n) {
  if (n < 0 || n >= model.pages.length) return;
  cancelPlacement();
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
  if (e.key === 'F11') {
    e.preventDefault();
    if (!e.repeat) native('fullscreen').catch(report);
    return;
  }
  if (e.key === 'Escape') {
    cancelCandidate();
    cancelPlacement();
    closeModal();
    if (!$('catalog').hidden) {
      openCatalog(false);
      $('component-library').focus();
    }
    openDrawer(false);
    $('ink-palette').hidden = true;
  }
  if (e.target.matches('input,textarea,[contenteditable=true]')) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    e.preventDefault();
    if (e.shiftKey) $('redo').click();
    else $('undo').click();
  }
});
listFiles();
setTool('pen');
render();
native('windowState').then(window.classroomWindowState).catch(report);
native('open').then(loadDocument).catch(report);
refreshClassroom();
setInterval(refreshClassroom, 700);
if (location.hash === '#components') openCatalog(true);
new ResizeObserver(renderSelected).observe($('paper'));
