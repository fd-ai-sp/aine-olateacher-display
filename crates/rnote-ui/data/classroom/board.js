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
function boxesOverlap(a, b, slack) {
  return a.x <= b.x + b.w + slack && a.x + a.w >= b.x - slack &&
    a.y <= b.y + b.h + slack && a.y + a.h >= b.y - slack;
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
  eraserMode: 'local',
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
  return JSON.stringify({ pages: model.pages, page: model.page }, (_key, value) =>
    value?.cutouts?.length ? {...value, cutFrame:cutFrame(value)} : value);
}
function record(before) {
  if (before === snapshot()) return;
  undoStack.push(before);
  if (undoStack.length > 36) undoStack.shift();
  redoStack = [];
}
function restore(from, to) {
  endText(true); cancelVertices(); closeToolMenu();
  cancelLocalErase();
  cancelPlacement();
  if (!from.length) return;
  to.push(snapshot());
  const saved = JSON.parse(from.pop());
  model.pages = saved.pages;
  model.page = saved.page;
  selectItems([]);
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
let previousFocus = null;
const assetUrl = (id) => '/assets/' + encodeURIComponent(id);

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
function arrowLines(a, b) {
  const len = distance(a, b) || 1,
    ux = (b.x - a.x) / len,
    uy = (b.y - a.y) / len;
  const head = Math.min(len * 0.26, Math.max(8, len * 0.16));
  const u = point(b.x - head * ux + head * 0.55 * uy, b.y - head * uy - head * 0.55 * ux);
  const v = point(b.x - head * ux - head * 0.55 * uy, b.y - head * uy + head * 0.55 * ux);
  return [[a, b], [u, b, v]];
}
function arrowPath(a, b) {
  return arrowLines(a, b).map(pathData).join(' ');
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
    closeToolMenu();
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
  cancelLocalErase();
  if (gesture?.fromCatalog) openCatalog(true);
});

function frameLines(item) {
  const [a, b, , d] = item.pts;
  const template = schoolByKey.get(item.kind);
  const paths = item.segments || (template ? template.variants[item.variant || 0] : frameTemplates[item.kind]);
  const project = ([x, y]) => {
    if (!template && !item.segments) { x /= 100; y /= 64; }
    return point(a.x + (b.x-a.x)*x + (d.x-a.x)*y, a.y + (b.y-a.y)*x + (d.y-a.y)*y);
  };
  return paths.map((line) => line.map(project));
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
  if (open) void refreshDrive();
  $('drawer').hidden = !open;
  $('workspace').classList.toggle('drawer-open', open);
  $('library').setAttribute('aria-expanded', String(open));
  $('ink-palette').hidden = true;
}
function showModal(title) {
  cancelLocalErase();
  if ($('modal').hidden) previousFocus = document.activeElement;
  cancelClassroomLogin();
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
  cancelClassroomLogin();
  $('modal-content').replaceChildren();
  $('modal').hidden = true;
  if (previousFocus?.isConnected) previousFocus.focus();
}
async function insertPicture(file) {
  try {
    const image = new Image();
    image.src = assetUrl(file.id);
    await image.decode();
    if (file.binding && file.binding !== classroomAccount?.binding) return;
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
// Align small tool popovers with their own button even when the dock wraps on a narrow screen.
function positionToolPopup(popup, trigger) {
  if (popup.hidden) return;
  const workspace = $('workspace').getBoundingClientRect();
  const button = trigger.getBoundingClientRect();
  const center = button.x + button.width / 2 - workspace.x;
  popup.style.setProperty('--menu-height', Math.max(70, button.top-workspace.top-36)+'px');
  const left = Math.max(6, Math.min(center - popup.offsetWidth / 2, workspace.width - popup.offsetWidth - 6));
  popup.style.left = left + 'px';
  popup.style.bottom = (workspace.bottom - button.top + 9) + 'px';
  popup.style.setProperty('--tip-x', (center - left) + 'px');
}
function setTool(tool) {
  if (editingText && tool !== 'text') endText(true);
  if (tool !== 'select') selectItems([]);
  if (tool !== 'text') pendingSymbol = '';
  cancelVertices();
  closeToolMenu();
  cancelLocalErase();
  if (tool !== 'component') clearPlacement();
  cancelCandidate();
  model.tool = tool;
  $('board').dataset.tool = tool;
  $('board').dataset.eraseMode = model.eraserMode;
  const more = ['shape','text','laser','pan','zoom','space'].includes(tool);
  $('more-tools').classList.toggle('active', more);
  $('more-tools').setAttribute('aria-pressed', String(more));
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
  const art = nativeArt.get(item);
  if (art?.pts === item.pts && art.result?.centerline?.length) return box(art.result.centerline);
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
  } else if (item.type === 'text') {
    el = textNode(item);
  } else if (item.type === 'ink') {
    el = svg('path', { d: pathData(p), fill: 'none' });
    if (item.brush === 'marker') el.setAttribute('opacity','.43');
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
    el = svg('path', { d: frameLines(item).map(pathData).join(' '), fill: item.kind === 'point' ? item.color : 'none' });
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
  if (item.type === 'ink' || item.type === 'shape') {
    el.setAttribute('stroke', item.color);
    el.setAttribute('stroke-width', outlineWidth(item));
    el.setAttribute('stroke-linejoin', 'round');
    el.setAttribute('stroke-linecap', 'round');
    if (item.type === 'shape') styleShape(item, el);
    if (usesNativeArt(item)) el = decoratedNode(item, el);
    if (item.cutouts?.length) el = maskedShape(item, el);
  }
  el.dataset.object = item.id;
  return el;
}
function renderSelected() {
  const g = $('selected');
  g.replaceChildren();
  const items = selectedItems();
  if (items.length > 1 || (items.length === 1 && items[0].type !== 'shape')) {
    selectionFrame(g, items); return;
  }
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

// Keep the original typography and measure it while the template is attached to the board.
const lessonParts = Array.from($('lesson').children, (node) => {
  const template = node.cloneNode(true);
  const { x, y, width: w, height: h } = node.getBBox();
  const bounds = { x, y, w, h };
  if (node.localName === 'path') {
    return { template, bounds, line: curveOutline(node), width: Number(node.getAttribute('stroke-width')) };
  }
  const corners = rectanglePoints(bounds);
  return { template, bounds, line: [...corners, corners[0]], width: 0 };
});

// The live board and the native export use the same surviving template fragments.
function renderLesson(p, layer) {
  layer.replaceChildren();
  if (!p.lesson) return;
  for (const [index, part] of lessonParts.entries()) {
    const paths = p.lessonCuts?.[index];
    if (!paths) {
      layer.append(part.template.cloneNode(true));
      continue;
    }
    for (const line of paths) {
      const fragment = part.template.cloneNode(true);
      fragment.setAttribute('d', pathData(line));
      layer.append(fragment);
    }
  }
}

function render() {
  const cur = page();
  $('world').setAttribute('transform', 'translate(' + (600 + viewOffset.x) + ' ' + (280 + viewOffset.y) + ') scale(' + model.zoom + ') translate(-600 -280)');
  renderLesson(cur, $('lesson'));
  renderNotes(cur.lesson && hasNotes(cur));
  const objects = $('objects');
  const markers = cur.items.filter(o => o.brush === 'marker');
  objects.replaceChildren(...markers.concat(cur.items.filter(o => o.brush !== 'marker')).map(objNode));
  renderSelected();
  $('pages').textContent = model.page + 1 + ' / ' + model.pages.length;
  $('prev').disabled = model.page === 0;
  $('next').disabled = model.page === model.pages.length - 1;
  $('undo').disabled = undoStack.length === 0;
  $('redo').disabled = redoStack.length === 0;
  $('scale').textContent = Math.round(model.zoom * 100) + '%';
  $('smaller').disabled = model.zoom <= 0.25;
  $('larger').disabled = model.zoom >= 4;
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
  // Highlighter ink is visually beneath ordinary objects regardless of insertion order.
  const hits = (o) => {
    const tolerance = Math.max(10, outlineWidth(o)/2 + 3);
    if (!inBox(p, bounds(o), tolerance)) return false;
    if (o.type !== 'ink') return true;
    const [line] = outlinePaths(o);
    return line.some((q,i) => i && lineError(p,line[i-1],q) <= tolerance);
  };
  return page().items.findLast(o => o.brush !== 'marker' && hits(o)) || page().items.findLast(o => o.brush === 'marker' && hits(o));
}

// Intersect one outline segment with the round footprint swept between two pointer events.
// The capsule is the union of its end disks and the rectangle joining their centers.
function erasedInterval(a, b, from, to, radius) {
  const dx = b.x - a.x, dy = b.y - a.y, length = Math.hypot(dx, dy);
  if (!length) return lineError(a, from, to) < radius ? [0, 1] : null;
  let enter = 1, leave = 0;
  function include(start, end) {
    const low = Math.max(0, start), high = Math.min(1, end);
    if (high - low > 1e-9) {
      enter = Math.min(enter, low);
      leave = Math.max(leave, high);
    }
  }
  function disk(center) {
    const x = center.x - a.x, y = center.y - a.y;
    const normal = (x * dy - y * dx) / length;
    if (Math.abs(normal) >= radius) return;
    const along = (x * dx + y * dy) / length;
    const half = Math.sqrt(radius * radius - normal * normal);
    include((along - half) / length, (along + half) / length);
  }
  function band(origin, delta, low, high) {
    if (delta === 0) return origin >= low && origin <= high ? [0, 1] : [1, 0];
    const t0 = (low - origin) / delta, t1 = (high - origin) / delta;
    return [Math.min(t0, t1), Math.max(t0, t1)];
  }
  disk(from);
  const sweep = distance(from, to);
  if (sweep) {
    disk(to);
    const ux = (to.x - from.x) / sweep, uy = (to.y - from.y) / sweep;
    const x = a.x - from.x, y = a.y - from.y;
    const along = band(x * ux + y * uy, dx * ux + dy * uy, 0, sweep);
    const across = band(y * ux - x * uy, dy * ux - dx * uy, -radius, radius);
    include(Math.max(along[0], across[0]), Math.min(along[1], across[1]));
  }
  return enter < leave ? [enter, leave] : null;
}

// Keep original vertices outside the sweep and interpolate exact endpoints on crossed segments.
// A null result keeps an untouched object (and its ID) verbatim.
function cutPath(points, from, to, radius) {
  const pieces = [];
  let piece = [points[0]], changed = false;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1], b = points[i];
    const cut = erasedInterval(a, b, from, to, radius);
    if (!cut) {
      piece.push(b);
      continue;
    }
    changed = true;
    const at = (t) => {
      const q = point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
      if (a.pressure != null && b.pressure != null) q.pressure = a.pressure + (b.pressure-a.pressure)*t;
      if (a.time != null && b.time != null) q.time = a.time + (b.time-a.time)*t;
      return q;
    };
    if (cut[0] > 0) piece.push(at(cut[0]));
    if (piece.length > 1) pieces.push(piece);
    piece = cut[1] < 1 ? [at(cut[1]), b] : [b];
  }
  if (!changed) return null;
  if (piece.length > 1) pieces.push(piece);
  // A closed outline has no real break at its first vertex.
  if (pieces.length > 1 && pieces[0][0] === points[0] &&
      pieces.at(-1).at(-1) === points.at(-1) && distance(points[0], points.at(-1)) < 1e-6) {
    const tail = pieces.pop();
    pieces[0] = tail.concat(pieces[0].slice(1));
  }
  return pieces;
}

function outlineWidth(item) {
  return item.width ?? (item.kind === 'grid' ? 2.3 : 4.1);
}

// Sample a visible SVG curve in page units before applying the same cuts as on brush strokes.
function curveOutline(curve) {
  const length = curve.getTotalLength();
  const steps = Math.max(2, Math.ceil(length / 3));
  const matrix = curve.transform.baseVal.consolidate()?.matrix;
  const line = Array.from({ length: steps + 1 }, (_, index) => {
    const p = curve.getPointAtLength(length * index / steps);
    const q = matrix ? p.matrixTransform(matrix) : p;
    return point(q.x, q.y);
  });
  if (curve.localName === 'ellipse') line[steps] = line[0];
  return line;
}

// Use the same visible constructions as the renderer. Sample only curved primitives;
// grids, arrows and solid projections keep their separate lines and original vertices.
function outlinePaths(item) {
  const pts = item.pts;
  if (item.type === 'ink') {
    const art = nativeArt.get(item);
    return [art?.pts === pts && art.result?.centerline?.length ? art.result.centerline : pts];
  }
  if (item.kind === 'arrow') return arrowLines(...pts);
  if (framedSchool(item.kind) || catalogByKey.get(item.kind)?.group === 'axes') return frameLines(item);
  if (['circle', 'ellipse', 'foci_ellipse', 'quadbez', 'cubbez'].includes(item.kind)) {
    const node = $('objects').querySelector('[data-object="' + item.id + '"]');
    const curve = node.querySelector('[data-outline]') || node;
    return [curveOutline(curve)];
  }
  if (item.kind === 'rect' || item.kind === 'triangle' || item.kind === 'polygon' || schoolByKey.get(item.kind)?.polygon) {
    const corners = item.kind === 'rect' && pts.length === 2 ? rectanglePoints(bounds(item)) : pts;
    return [[...corners, corners[0]]];
  }
  return [pts];
}

// An absent entry keeps the original part, an empty list removes it, and a cut stroke
// stores its surviving points. Existing boards have no edits until the teacher erases a part.
function eraseLesson(from, to, whole) {
  const current = page();
  if (!current.lesson) return false;
  const edits = current.lessonCuts ?? {};
  const sweep = box([from, to]);
  let changed = false;
  // Work from front to back so a whole-object tap removes the text above its highlight.
  for (let index = lessonParts.length - 1; index >= 0; index--) {
    const { bounds, line, width } = lessonParts[index];
    const paths = edits[index] ?? [line];
    const radius = gesture.radius + width / 2;
    if (!paths.length || !boxesOverlap(sweep, bounds, radius)) continue;
    if (!width) {
      const hit = inBox(from, bounds) || inBox(to, bounds) ||
        line.some((p, i) => i && erasedInterval(line[i - 1], p, from, to, radius));
      if (!hit) continue;
      edits[index] = [];
    } else {
      const cuts = paths.map((points) => cutPath(points, from, to, radius));
      if (cuts.every((cut) => cut === null)) continue;
      edits[index] = whole ? [] : cuts.flatMap((cut, i) => cut ?? [paths[i]]);
    }
    changed = true;
    if (whole && from === to) break;
  }
  if (changed) current.lessonCuts = edits;
  return changed;
}

function eraseBetween(from, to) {
  let changed = false;
  const sweep = box([from, to]);
  const remaining = page().items.flatMap((item) => {
    if (item.type !== 'shape' && item.type !== 'ink') return [item];
    let entry = gesture.outlines.get(item);
    if (!entry) {
      entry = { bounds: item.kind === 'arrow' ? box(arrowLines(...item.pts).flat()) : bounds(item) };
      gesture.outlines.set(item, entry);
    }
    const width = outlineWidth(item), radius = gesture.radius + width / 2;
    if (!boxesOverlap(sweep, entry.bounds, radius)) return [item];
    entry.paths ??= outlinePaths(item);
    if (item.fill) {
      const hit = isInsidePolygon(from,entry.paths[0]) || isInsidePolygon(to,entry.paths[0]) ||
        entry.paths.some(line => line.some((p,i) => i && erasedInterval(line[i-1],p,from,to,radius)));
      if (hit && cutFilledShape(item,from,to,gesture.radius)) changed = true;
      return [item];
    }
    const cuts = entry.paths.map((pts) => cutPath(pts, from, to, radius));
    if (cuts.every((cut) => cut === null)) return [item];
    changed = true;
    return cuts.flatMap((cut, i) => (cut ?? [entry.paths[i]]).map((pts) => {
      const fragment = item.type === 'ink' ? {...item, id:++id, pts} : stroke(pts, item.color);
      if (item.type === 'ink' && entry.paths[0] !== item.pts) fragment.builder = 'simple';
      if (item.opacity != null) fragment.opacity = item.opacity;
      if (width !== 4.1) fragment.width = width;
      return fragment;
    }));
  });
  if (changed) page().items = remaining;
  return eraseLesson(from, to, false) || changed;
}

function advanceEraser(event) {
  let changed = false;
  // A pen can report several turns in one browser event. Keep all of them, including pointerup.
  for (const sample of [...(event.getCoalescedEvents?.() ?? []), event]) {
    const p = local(sample);
    if (p.x === gesture.last.x && p.y === gesture.last.y) continue;
    if (model.eraserMode === 'object' ? eraseWholeObjects(gesture.last,p) : eraseBetween(gesture.last,p)) changed = true;
    gesture.last = p;
  }
  if (changed) render();
}

function eraseWholeObjects(from,to) {
  const touched = objectAt(to), original = page().items;
  page().items = original.filter(item => {
    if (item === touched) return false;
    if (from === to) return true;
    const b = bounds(item), sweep = box([from,to]), r = gesture.radius;
    if (!boxesOverlap(b, sweep, r)) return true;
    return !selectableLines(item).some(line => line.some((p,i) => i && erasedInterval(line[i-1],p,from,to,r)));
  });
  if (from === to && touched) return true;
  return eraseLesson(from, to, true) || page().items.length !== original.length;
}

function drawGesture() {
  const g = $('gesture');
  g.replaceChildren();
  if (!gesture) return;
  if (previewToolInput(gesture, g)) return;
  if (gesture.mode === 'component') {
    previewComponent(gesture, gesture.last);
  } else if (gesture.mode === 'eraser') {
    g.append(svg('circle', {
      cx: gesture.last.x, cy: gesture.last.y, r: gesture.radius,
      fill: '#ffffff33', stroke: '#316a57', 'stroke-width': 1.5, 'vector-effect': 'non-scaling-stroke',
    }));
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
    g.append(penPreview(penItem(gesture.points, id + 1)));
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
    o.pts = orig.map((q) => translatePoint(q, dx, dy));
    return;
  }
  const i = data.index;
  if (toolPrefs.lockAspect && typeof i === 'number' && orig.length > 2) {
    const anchor = orig[(i + Math.floor(orig.length / 2)) % orig.length];
    const factor = Math.max(.05, distance(anchor, p) / Math.max(.001, distance(anchor, orig[i])));
    o.pts = orig.map(q => ({...q, x:anchor.x+(q.x-anchor.x)*factor, y:anchor.y+(q.y-anchor.y)*factor}));
    return;
  }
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
    if (toolPrefs.lockAspect) {
      const axis = i === 1 ? 'x' : 'y', scale = Math.abs(q[axis]-orig[0][axis]) / Math.max(.01,Math.abs(orig[1][axis]-orig[0][axis]));
      o.pts[1] = point(orig[0].x+(orig[1].x-orig[0].x)*scale,orig[0].y+(orig[1].y-orig[0].y)*scale); return;
    }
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
  closeToolMenu();
  cancelCandidate();
  const p = local(e);
  const old = snapshot();
  const mode = model.tool;
  const handle = mode === 'select' ? handleAt(p) : undefined;
  const extra = startToolInput(e, p, old);
  if (extra === true) return;
  if (extra) {
    gesture = extra;
  } else if (mode === 'component' && placementKey) {
    gesture = { mode, key: placementKey, start: p, last: p, before: old };
  } else if (mode === 'select') {
    const item = handle !== undefined ? page().items.find((o) => o.id === model.selected) : objectAt(p);
    selectItems(item ? [item] : []);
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
    model.selected = null;
    gesture = { mode, last: p, before: old, radius: 14 / $('world').getScreenCTM().a, outlines: new WeakMap() };
    if (model.eraserMode === 'object' ? eraseWholeObjects(p,p) : eraseBetween(p,p)) render();
  } else {
    model.selected = null;
    renderSelected();
    gesture = { mode, start: p, last: p, before: old, startTime:e.timeStamp, points: [mode === 'pen' ? pressurePoint(e,e.timeStamp) : p] };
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
    if (vertexDraft && e.isPrimary && !e.buttons) previewVertices(local(e));
    if (gridDraft && e.isPrimary && !e.buttons) $('gesture').replaceChildren(objNode(gridShape(gridDraft,local(e))));
    if (placementKey && e.isPrimary && !e.buttons) {
      const p = local(e);
      previewComponent({ key: placementKey, start: p }, p);
    }
    return;
  }
  if (gesture.pointer !== e.pointerId) return;
  if (gesture.mode === 'eraser') {
    advanceEraser(e);
    drawGesture();
    return;
  }
  const p = local(e);
  if (moveToolInput(gesture, e, p)) return;
  gesture.last = gesture.fromCatalog && !overBoard(e) ? null : p;
  if (gesture.mode === 'pen') {
    appendPenSamples(e);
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
  if (finishToolInput(g, e, p)) {
    gesture = null; drawGesture(); render(); return;
  }
  if (g.mode === 'eraser') {
    advanceEraser(e);
    record(g.before);
  }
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
    appendPenSamples(e);
    if (g.points.length === 1) g.points.push(translatePoint(g.points[0], .1, .1));
    const item = penItem(g.points, id + 1);
    item.id = ++id;
    page().items.push(item);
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
function cancelBoardGesture() {
  if (gesture.fromCatalog) {
    openCatalog(true);
    return;
  }
  const old = JSON.parse(gesture.before);
  const pointer = gesture.pointer;
  if (gesture.offset) { Object.assign(viewOffset, gesture.offset); model.zoom = gesture.zoom; }
  model.pages = old.pages;
  model.page = old.page;
  gesture = null;
  if ($('board').hasPointerCapture(pointer)) $('board').releasePointerCapture(pointer);
  drawGesture();
  render();
}
function cancelLocalErase() {
  if (gesture?.mode === 'eraser') cancelBoardGesture();
}
$('board').addEventListener('pointercancel', (e) => {
  if (gesture?.pointer === e.pointerId) cancelBoardGesture();
});
$('board').addEventListener('lostpointercapture', (e) => {
  if (!gesture?.fromCatalog && gesture?.pointer === e.pointerId) cancelBoardGesture();
});
document.querySelector('[data-tool="geo"]').onclick = () => {
  setTool('geo'); renderSelected(); notify('用笔框住一个图形');
};
document.querySelectorAll('[data-filter]').forEach(
  (b) =>
    (b.onclick = () => {
      filter = b.dataset.filter;
      listFiles();
    })
);
installToolMenus();
installToolInput();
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
  const lesson = svg('g', { 'pointer-events': 'none' });
  renderLesson(p, lesson);
  root.append(lesson);
  const previous = $('figure-notes').cloneNode(true);
  renderNotes(hasNotes(p));
  root.append($('figure-notes').cloneNode(true));
  $('figure-notes').replaceWith(previous);
  return new XMLSerializer().serializeToString(root);
}
function loadDocument(data) {
  if (!data) return;
  cancelLocalErase();
  cancelPlacement();
  endText(false); selectItems([]);
  Object.assign(viewOffset, {x:0,y:0}); model.zoom = 1;
  model.pages = data.pages;
  model.page = data.page;
  model.selected = null;
  id = model.pages.reduce((max, p) => p.items.reduce((m, o) => Math.max(m, o.id), max), 0);
  undoStack = [];
  redoStack = [];
  setTool('select');
  render();
}
function boardDocumentArgs() {
  return { scene: JSON.parse(snapshot()), lessons: model.pages.map(lessonLayer) };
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
          await native('save', boardDocumentArgs());
          closeModal();
          notify('已保存随堂板书.rnote');
        } catch (err) {
          report(err);
        }
      },
      'act primary'
    ),
    cloudBoardSaveAction(),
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
  endText(true); closeToolMenu(); cancelVertices(); selectItems([]);
  $('laser-trails').replaceChildren();
  cancelLocalErase();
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
  cancelLocalErase();
  const old = snapshot();
  model.pages.push({ lesson: false, items: [] });
  switchPage(model.pages.length - 1);
  record(old);
  render();
};
$('smaller').onclick = () => {
  model.zoom = Math.max(0.25, model.zoom - 0.25);
  render();
};
$('larger').onclick = () => {
  model.zoom = Math.min(4, model.zoom + 0.25);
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
    if (menuOwner) { closeToolMenu(true); return; }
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
void checkClassroomAccount();
if (location.hash === '#components') openCatalog(true);
new ResizeObserver(renderSelected).observe($('paper'));
