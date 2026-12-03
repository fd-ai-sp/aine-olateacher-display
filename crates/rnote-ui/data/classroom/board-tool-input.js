'use strict';
// Document input is expressed in page coordinates. View motion and laser traces are transient.
const viewOffset = { x: 0, y: 0 };
const shapeHints = {
  foci_ellipse: '依次点两个焦点和椭圆上的一点',
  quadbez: '依次点起点、控制点和终点',
  cubbez: '依次点起点、两个控制点和终点',
  polyline: '逐点画折线，双击或按回车完成',
  polygon: '逐点画多边形，点起点、双击或按回车闭合',
};
let vertexDraft = null,
  gridDraft = null,
  selectedIds = new Set(),
  editingText = null,
  pendingSymbol = '';
function selectedItems() {
  return page().items.filter((item) => selectedIds.has(item.id) || item.id === model.selected);
}
function selectItems(items) {
  selectedIds = new Set(items.map((item) => item.id));
  model.selected = items.length === 1 ? items[0].id : null;
}
function translatePoint(p, dx, dy) {
  return { ...p, x: p.x + dx, y: p.y + dy };
}
function selectionAction(action) {
  const selected = selectedItems(),
    before = snapshot();
  switch (action) {
    case 'all':
      selectItems(page().items);
      break;
    case 'none':
      selectItems([]);
      break;
    case 'lock':
      toolPrefs.lockAspect = !toolPrefs.lockAspect;
      break;
    case 'duplicate': {
      const copies = selected.map((item) => ({
        ...structuredClone(item),
        id: ++id,
        pts: item.pts.map((p) => translatePoint(p, 18, 18)),
      }));
      page().items.push(...copies);
      selectItems(copies);
      break;
    }
    case 'delete': {
      const ids = new Set(selected.map((item) => item.id));
      page().items = page().items.filter((item) => !ids.has(item.id));
      selectItems([]);
      break;
    }
    case 'invert':
      invertSelection(selected).catch(report);
      return;
  }
  record(before);
  render();
}
async function invertSelection(items) {
  const current = page(),
    selected = items.filter((o) => o.type !== 'image');
  const colors = [...new Set(selected.flatMap((o) => [o.color, o.fill]).filter(Boolean))];
  if (!colors.length) return;
  const inverted = await native('invertColors', { colors });
  if (page() !== current) return;
  const before = snapshot();
  for (const o of selected) {
    if (!current.items.includes(o)) continue;
    o.color = inverted[o.color] || o.color;
    if (o.fill) o.fill = inverted[o.fill] || o.fill;
  }
  record(before);
  render();
}
function combinedBounds(items) {
  return box(
    items.flatMap((i) => {
      const b = bounds(i);
      return [point(b.x, b.y), point(b.x + b.w, b.y + b.h)];
    })
  );
}
function selectionFrame(g, items) {
  if (!items.length) return;
  const b = combinedBounds(items);
  g.append(
    svg('rect', {
      x: b.x - 5,
      y: b.y - 5,
      width: b.w + 10,
      height: b.h + 10,
      fill: 'none',
      stroke: '#2e8d72',
      'stroke-width': 1.5,
      'stroke-dasharray': '7 6',
    })
  );
  rectanglePoints(b).forEach((p, i) => {
    g.append(
      svg('circle', { cx: p.x, cy: p.y, r: 5, fill: '#fffef8', stroke: '#117056', 'stroke-width': 2 })
    );
    const hit = svg('circle', { cx: p.x, cy: p.y, r: 10, fill: 'transparent' });
    hit.dataset.handle = 'size' + i;
    g.append(hit);
  });
}
function pressurePoint(e, startTime, fallback = 1) {
  const p = local(e);
  p.pressure = e.pointerType === 'pen' ? e.pressure || fallback : 1;
  p.time = Math.max(0, e.timeStamp - startTime);
  return p;
}
function appendPenSamples(e) {
  for (const sample of [...(e.getCoalescedEvents?.() || []), e]) {
    const last = gesture.points.at(-1),
      p = pressurePoint(sample, gesture.startTime, last.pressure);
    if (distance(p, last) > 0.02 || p.pressure !== last.pressure) gesture.points.push(p);
  }
}
function penItem(points, seed) {
  const brush = toolPrefs.brush,
    config = toolPrefs.brushes[brush];
  return { type: 'ink', brush, ...config, seed, pts: points, color: model.color };
}
function pressureFactor(v, curve) {
  return curve === 'const' ? 1 : Math.pow(v ?? 1, { sqrt: 0.5, cbrt: 1 / 3, pow2: 2, pow3: 3 }[curve] || 1);
}
function penPreview(item) {
  const pts = item.pts,
    width = outlineWidth(item);
  const attrs = {
    d: pathData(pts),
    fill: 'none',
    stroke: item.color,
    'stroke-width': width,
    'stroke-linejoin': 'round',
    'stroke-linecap': 'round',
  };
  if (item.brush === 'marker') return svg('path', { ...attrs, opacity: 0.43 });
  if (item.brush === 'textured')
    return svg('path', { ...attrs, 'stroke-dasharray': '.4 1.9', 'stroke-linecap': 'butt', opacity: 0.75 });
  if (item.pressureCurve !== 'const' && pts.some((p) => (p.pressure ?? 1) < 0.99)) {
    const g = svg('g', {});
    for (let i = 1; i < pts.length; i++)
      g.append(
        svg('path', {
          ...attrs,
          d: pathData([pts[i - 1], pts[i]]),
          'stroke-width':
            width * pressureFactor((pts[i - 1].pressure + pts[i].pressure) / 2, item.pressureCurve),
        })
      );
    return g;
  }
  return svg('path', attrs);
}
const nativeArt = new WeakMap();
function usesNativeArt(item) {
  return (
    item.shapeStyle === 'rough' ||
    item.brush === 'textured' ||
    (item.type === 'ink' &&
      ((item.builder && item.builder !== 'simple') ||
        (item.pressureCurve !== 'const' && item.pts.some((p) => (p.pressure ?? 1) < 0.99))))
  );
}
function decoratedNode(item, outline) {
  const g = svg('g', {});
  outline.dataset.outline = '';
  g.append(outline);
  if (item.type === 'ink') {
    outline.setAttribute('display', 'none');
    g.append(penPreview(item));
  }
  if (item.id == null) return g;
  // The browser applies cutouts after compositing. Cache the underlying native drawing separately.
  const signatureOf = ({ cutouts, cutFrame, ...drawing }) => JSON.stringify(drawing);
  const signature = signatureOf(item);
  let art = nativeArt.get(item);
  if (art?.signature !== signature) {
    if (gesture) return g;
    art = { signature, pts: item.pts, result: null };
    nativeArt.set(item, art);
    native('renderToolItem', { item })
      .then((result) => {
        if (!result || nativeArt.get(item) !== art) return;
        art.result = result;
        const current = $('objects').querySelector('[data-object="' + item.id + '"]');
        if (current && !gesture && page().items.includes(item) && signatureOf(item) === signature)
          current.replaceWith(objNode(item));
      })
      .catch(report);
  }
  if (art.result) {
    const r = art.result;
    art.href ??= 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(r.svg);
    outline.setAttribute('display', 'none');
    g.replaceChildren(
      outline,
      svg('image', {
        x: r.x,
        y: r.y,
        width: r.w,
        height: r.h,
        href: art.href,
        preserveAspectRatio: 'none',
        'data-native-art': '',
      })
    );
  }
  return g;
}
function styleShape(item, el) {
  if (item.opacity != null) el.setAttribute('opacity', item.opacity);
  if (
    item.fill &&
    (['rect', 'ellipse', 'polygon', 'foci_ellipse'].includes(item.kind) ||
      schoolByKey.get(item.kind)?.polygon)
  )
    el.setAttribute('fill', item.fill);
  const w = outlineWidth(item),
    ratio = {
      dotted: [0.01, 2],
      dashed_narrow: [2.7, 2.2],
      dashed_equidistant: [2.7, 3.7],
      dashed_wide: [2.7, 5.4],
    }[item.lineStyle];
  if (ratio) el.setAttribute('stroke-dasharray', ratio.map((x) => x * w).join(' '));
  if (item.lineCap === 'straight' && item.lineStyle !== 'dotted') el.setAttribute('stroke-linecap', 'butt');
}
function shapeItem(kind, pts, seed) {
  const p = toolPrefs;
  return {
    type: 'shape',
    kind,
    pts,
    seed,
    color: model.color,
    width: p.shapeWidth,
    shapeStyle: p.shapeStyle,
    lineStyle: p.lineStyle,
    lineCap: p.lineCap,
    ...(p.highlight ? { opacity: p.opacity / 100 } : {}),
    ...(p.fill && ['rect', 'ellipse', 'polygon', 'foci_ellipse'].includes(kind)
      ? { fill: p.fillColor, fillStyle: p.fillStyle, hachureAngle: (p.hachureAngle * Math.PI) / 180 }
      : {}),
  };
}

// Store eraser footprints in the shape's axes so holes follow a move, resize or rotation.
function cutFrame(item) {
  if (['ellipse', 'foci_ellipse', 'circle'].includes(item.kind)) {
    const [a, b] = item.pts;
    const f =
      item.kind === 'foci_ellipse'
        ? ellipseFromFoci(item.pts)
        : { center: a, rx: Math.abs(b.x - a.x), ry: Math.abs(b.y - a.y), angle: item.angle || 0 };
    const co = Math.cos(f.angle),
      si = Math.sin(f.angle);
    return [co * f.rx, si * f.rx, -si * f.ry, co * f.ry, f.center.x, f.center.y];
  }
  const [a, b] = item.pts;
  for (const c of item.pts.slice(2).reverse()) {
    const basis = [b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y, a.x, a.y];
    if (Math.abs(basis[0] * basis[3] - basis[1] * basis[2]) > 0.001) return basis;
  }
  const box = bounds(item);
  return [box.w || 1, 0, 0, box.h || 1, box.x, box.y];
}
function cutFilledShape(item, from, to, radius) {
  const inverse = new DOMMatrix(cutFrame(item)).inverse();
  if (!Number.isFinite(inverse.a)) return false;
  const angle = Math.atan2(to.y - from.y, to.x - from.x),
    ring = [];
  for (const [p, start] of [
    [from, Math.PI / 2],
    [to, -Math.PI / 2],
  ]) {
    for (let i = 0; i <= 12; i++) {
      const theta = angle + start + (Math.PI * i) / 12;
      const q = new DOMPoint(p.x + radius * Math.cos(theta), p.y + radius * Math.sin(theta)).matrixTransform(
        inverse
      );
      ring.push([q.x, q.y]);
    }
  }
  (item.cutouts ??= []).push(ring);
  return true;
}
function maskedShape(item, el) {
  const b = bounds(item),
    region = { x: b.x - 32, y: b.y - 32, width: b.w + 64, height: b.h + 64 };
  const g = svg('g', {}),
    defs = svg('defs', {}),
    key = 'fill-cut-' + item.id;
  const mask = svg('mask', { id: key, maskUnits: 'userSpaceOnUse', ...region });
  const holes = svg('g', { transform: 'matrix(' + cutFrame(item).join(' ') + ')', fill: 'black' });
  for (const ring of item.cutouts)
    holes.append(svg('polygon', { points: ring.map((p) => p.join(',')).join(' ') }));
  mask.append(svg('rect', { ...region, fill: 'white' }), holes);
  defs.append(mask);
  if (!el.querySelector('[data-outline]')) el.dataset.outline = '';
  const content = svg('g', { mask: 'url(#' + key + ')' });
  content.append(el);
  g.append(defs, content);
  return g;
}
function constrainEnd(a, b) {
  let dx = b.x - a.x,
    dy = b.y - a.y;
  const ratio = toolPrefs.ratio;
  if (ratio === 'free') return b;
  if (ratio === 'horizontal') return point(b.x, a.y);
  if (ratio === 'vertical') return point(a.x, b.y);
  const [w, h] = ratio.split(':').map(Number),
    r = ratio === 'golden' ? (Math.sqrt(5) + 1) / 2 : w / h;
  if (Math.abs(dx) >= Math.abs(dy) * r) dy = ((Math.sign(dy) || 1) * Math.abs(dx)) / r;
  else dx = (Math.sign(dx) || 1) * Math.abs(dy) * r;
  return point(a.x + dx, a.y + dy);
}
function draggedShape(g, p) {
  const kind = toolPrefs.shape,
    a = g.start;
  const b = constrainEnd(a, p);
  if (kind === 'ellipse') return shapeItem('ellipse', [a, b], g.seed);
  if (kind === 'grid') {
    if (gridDraft) return gridShape(gridDraft, p);
    return shapeItem('rect', rectanglePoints(box([a, b])), g.seed);
  }
  if (kind.includes('coord_system')) {
    const center = point(a.x, b.y),
      ends = [a, b],
      dx = b.x - a.x,
      dy = b.y - a.y;
    if (!kind.startsWith('quadrant'))
      ends.push(translatePoint(center, -dx, 0), translatePoint(center, 0, dy));
    if (kind === 'coord_system_3d') {
      const depth = (Math.abs(dx) + Math.abs(dy)) / 4;
      ends.push(translatePoint(center, -depth, depth), translatePoint(center, depth, -depth));
    }
    const rect = box([center, ...ends]);
    const unit = (q) => [(q.x - rect.x) / (rect.w || 1), (q.y - rect.y) / (rect.h || 1)];
    return {
      ...shapeItem(kind, rectanglePoints(rect), g.seed),
      segments: ends.map((q) => [unit(center), unit(q)]),
    };
  }
  const geom = placedGeometry(catalogByKey.get(kind), a, b, $('world').getScreenCTM().a);
  return shapeItem(geom.kind, geom.pts, g.seed);
}
function gridShape(d, p) {
  const count = (delta, cell) => Math.min(100, Math.max(1, Math.floor(delta / cell + 0.001)));
  const cols = count(p.x - d.start.x, d.dx),
    rows = count(p.y - d.start.y, d.dy);
  const rect = box([d.start, translatePoint(d.start, cols * d.dx, rows * d.dy)]),
    segments = [];
  for (let i = 0; i <= cols; i++)
    segments.push([
      [i / cols, 0],
      [i / cols, 1],
    ]);
  for (let j = 0; j <= rows; j++)
    segments.push([
      [0, j / rows],
      [1, j / rows],
    ]);
  return { ...shapeItem('grid', rectanglePoints(rect), d.seed), segments };
}
function cancelVertices() {
  vertexDraft = null;
  gridDraft = null;
  if (!gesture) $('gesture').replaceChildren();
}
function finishVertices() {
  if (!vertexDraft) return;
  const d = vertexDraft,
    min = d.kind === 'polyline' ? 2 : d.kind === 'cubbez' ? 4 : 3;
  if (d.pts.length < min) return;
  const item = shapeItem(d.kind, d.pts, d.seed);
  item.id = ++id;
  const before = snapshot();
  page().items.push(item);
  cancelVertices();
  record(before);
  render();
}
function vertexAt(p) {
  const kind = toolPrefs.shape;
  if (!vertexDraft) vertexDraft = { kind, pts: [], seed: id + 1 };
  const d = vertexDraft,
    pts = d.pts;
  const epsilon = 7 / $('world').getScreenCTM().a;
  if (kind === 'polygon' && pts.length >= 3 && distance(p, pts[0]) <= epsilon) {
    finishVertices();
    return;
  }
  if (!pts.length || distance(p, pts.at(-1)) > epsilon)
    pts.push(pts.length ? constrainEnd(pts.at(-1), p) : p);
  const count = { foci_ellipse: 3, quadbez: 3, cubbez: 4 }[kind];
  if (count && count === pts.length) finishVertices();
  else previewVertices(p);
}
function previewVertices(p) {
  if (!vertexDraft) return;
  const d = vertexDraft,
    pts = [...d.pts, constrainEnd(d.pts.at(-1), p)],
    layer = $('gesture');
  const ready =
    (d.kind === 'cubbez' && pts.length === 4) ||
    (['foci_ellipse', 'quadbez'].includes(d.kind) && pts.length === 3);
  layer.replaceChildren(
    ready
      ? objNode(shapeItem(d.kind, pts, d.seed))
      : svg('path', {
          d: pathData(pts),
          fill: 'none',
          stroke: model.color,
          'stroke-width': 2,
          'stroke-dasharray': '6 4',
        })
  );
  for (const v of d.pts)
    layer.append(svg('circle', { cx: v.x, cy: v.y, r: 3.5, fill: '#fffefa', stroke: '#126650' }));
}
function isInsidePolygon(p, vertices) {
  let inside = false;
  for (let i = 0, j = vertices.length - 1; i < vertices.length; j = i++) {
    const a = vertices[i],
      b = vertices[j];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) inside = !inside;
  }
  return inside;
}
function selectableLines(item) {
  if (item.type === 'text' || item.type === 'image') {
    const c = rectanglePoints(bounds(item));
    return [[...c, c[0]]];
  }
  return outlinePaths(item);
}
function selectRegion(g) {
  const rect = box([g.start, g.last]),
    paths = g.points;
  const matches = page().items.filter((item) => {
    const lines = selectableLines(item);
    if (g.kind === 'rectangle') return lines.every((line) => line.every((p) => inBox(p, rect, 1)));
    if (g.kind === 'lasso')
      return paths.length > 2 && lines.every((line) => line.every((p) => isInsidePolygon(p, paths)));
    for (let i = 1; i < paths.length; i++) {
      if (
        lines.some((line) =>
          line.some((p, j) => j && erasedInterval(line[j - 1], p, paths[i - 1], paths[i], 3))
        )
      )
        return true;
      if ((item.type === 'image' || item.type === 'text') && inBox(paths[i], bounds(item))) return true;
    }
    return false;
  });
  selectItems(matches);
}
function textCSS(el, style, color, scale = 1) {
  Object.assign(el.style, {
    fontFamily: style.family + ', sans-serif',
    fontSize: style.size * scale + 'px',
    fontWeight: style.bold ? '700' : '400',
    fontStyle: style.italic ? 'italic' : 'normal',
    textDecoration:
      [style.underline ? 'underline' : '', style.strike ? 'line-through' : ''].join(' ').trim() || 'none',
    textAlign: { start: 'left', center: 'center', end: 'right', fill: 'justify' }[style.align],
    lineHeight: '1.32',
    color,
  });
}
function textNode(item) {
  const b = bounds(item),
    out = svg('foreignObject', { x: b.x, y: b.y, width: b.w, height: b.h, overflow: 'visible' });
  const content = document.createElement('div');
  content.style.whiteSpace = 'pre-wrap';
  content.style.overflowWrap = 'anywhere';
  textCSS(content, item.textStyle, item.color);
  content.textContent = item.text;
  out.append(content);
  return out;
}
function resizeEditor() {
  if (!editingText) return;
  const { el } = editingText;
  el.style.height = '1px';
  el.style.height = el.scrollHeight + 3 + 'px';
}
function updateTextFormat() {
  if (editingText) {
    textCSS(editingText.el, toolPrefs.text, model.color, $('world').getScreenCTM().a);
    resizeEditor();
  }
}
function insertTextSymbol(symbol) {
  if (!editingText) {
    pendingSymbol += symbol;
    notify('点画布放置文字');
    return;
  }
  const el = editingText.el;
  el.setRangeText(symbol, el.selectionStart, el.selectionEnd, 'end');
  el.focus();
  resizeEditor();
}
function beginText(p, item) {
  endText(true);
  const el = document.createElement('textarea'),
    world = $('world').getScreenCTM(),
    paper = $('paper').getBoundingClientRect();
  const origin = item ? item.pts[0] : p,
    at = new DOMPoint(origin.x, origin.y).matrixTransform(world);
  if (item) {
    Object.assign(toolPrefs.text, item.textStyle);
    setInkColor(item.color);
  }
  const width = item ? bounds(item).w : Math.max(100, Math.min(310, (paper.right - at.x) / world.a));
  el.id = 'text-editor';
  el.setAttribute('aria-label', '板书文字');
  el.style.left = at.x - paper.left + 'px';
  el.style.top = at.y - paper.top + 'px';
  el.style.width = width * world.a + 'px';
  el.value = (item?.text || '') + pendingSymbol;
  pendingSymbol = '';
  editingText = { el, item, origin, width };
  $('paper').append(el);
  if (item) $('objects').querySelector('[data-object="' + item.id + '"]').style.visibility = 'hidden';
  el.oninput = resizeEditor;
  el.onkeydown = (e) => {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Escape' || (e.key === 'Enter' && (e.ctrlKey || e.metaKey))) {
      e.preventDefault();
      e.stopPropagation();
      endText(e.key !== 'Escape');
      $('board').focus();
    }
  };
  updateTextFormat();
  el.focus();
  el.setSelectionRange(el.value.length, el.value.length);
}
function endText(commit) {
  if (!editingText) return;
  const { el, item, origin, width } = editingText,
    before = snapshot(),
    height = (el.offsetHeight + 2) / $('world').getScreenCTM().a;
  editingText = null;
  if (commit) {
    if (el.value.length) {
      const data = {
        type: 'text',
        pts: [origin, point(origin.x + width, origin.y + height)],
        text: el.value,
        textStyle: { ...toolPrefs.text },
        color: model.color,
      };
      if (item) Object.assign(item, data);
      else page().items.push({ ...data, id: ++id });
    } else if (item) page().items = page().items.filter((o) => o !== item);
  }
  el.remove();
  record(before);
  render();
}
function boardViewPoint(e) {
  const v = new DOMPoint(e.clientX, e.clientY).matrixTransform($('board').getScreenCTM().inverse());
  return point(v.x, v.y);
}
function zoomAt(anchor, zoom, base = model.zoom, offset = viewOffset) {
  const next = Math.max(0.25, Math.min(4, zoom));
  const dx = offset.x + (anchor.x - 600) * (base - next),
    dy = offset.y + (anchor.y - 280) * (base - next);
  viewOffset.x = dx;
  viewOffset.y = dy;
  model.zoom = next;
  render();
}
function laserPath(pts) {
  return svg('path', {
    d: pathData(pts),
    fill: 'none',
    stroke: '#ea4939',
    'stroke-width': 3.8,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  });
}
// Return a captured gesture, true for a completed click, or null to use the ordinary board handler.
function startToolInput(e, p, before) {
  const mode = model.tool,
    base = { mode, start: p, last: p, before };
  if (mode === 'text') {
    const hit = objectAt(p);
    beginText(p, hit?.type === 'text' ? hit : null);
    return true;
  }
  if (mode === 'shape' && shapeHints[toolPrefs.shape]) {
    vertexAt(p);
    return true;
  }
  if (mode === 'shape') return { ...base, seed: id + 1 };
  if (mode === 'pan' || mode === 'zoom')
    return { ...base, screen: boardViewPoint(e), zoom: model.zoom, offset: { ...viewOffset } };
  if (mode === 'space') {
    const originals = page()
      .items.filter((o) => {
        const b = bounds(o);
        return (
          b.y >= p.y &&
          (!toolPrefs.limitSpaceY || b.y + b.h <= 560) &&
          (!toolPrefs.limitSpaceX || (b.x >= 0 && b.x + b.w <= 1200))
        );
      })
      .map((o) => [o, o.pts]);
    return { ...base, originals };
  }
  if (mode === 'laser') return { ...base, points: [p] };
  if (mode !== 'select') return null;
  const targets = selectedItems();
  const handle = handleAt(p);
  if (handle?.startsWith('size') || (!handle && targets.length > 1 && targets.includes(objectAt(p)))) {
    return {
      ...base,
      mode: handle ? 'resizeGroup' : 'moveGroup',
      handle,
      frame: combinedBounds(targets),
      originals: targets.map((o) => [o, o.pts, o.textStyle?.size, outlineWidth(o)]),
    };
  }
  if (toolPrefs.select !== 'single' && handle === undefined)
    return { ...base, mode: 'selectRegion', kind: toolPrefs.select, points: [p] };
  return null;
}
function moveToolInput(g, e, p) {
  switch (g.mode) {
    case 'pan': {
      const at = boardViewPoint(e);
      viewOffset.x = g.offset.x + at.x - g.screen.x;
      viewOffset.y = g.offset.y + at.y - g.screen.y;
      render();
      break;
    }
    case 'zoom':
      zoomAt(g.start, g.zoom * Math.exp((g.screen.y - boardViewPoint(e).y) / 180), g.zoom, g.offset);
      break;
    case 'moveGroup':
    case 'space':
      for (const [o, pts] of g.originals)
        o.pts = pts.map((q) => translatePoint(q, g.mode === 'space' ? 0 : p.x - g.start.x, p.y - g.start.y));
      render();
      break;
    case 'resizeGroup': {
      const i = Number(g.handle.slice(4)),
        corners = rectanglePoints(g.frame),
        anchor = corners[(i + 2) % 4];
      const delta = (a, b) => (Math.abs(b) < 0.001 ? 1 : Math.max(0.05, a / b));
      let sx = delta(p.x - anchor.x, g.start.x - anchor.x),
        sy = delta(p.y - anchor.y, g.start.y - anchor.y);
      if (toolPrefs.lockAspect || e.shiftKey) sx = sy = Math.max(sx, sy);
      for (const [o, pts, size, width] of g.originals) {
        o.pts = pts.map((q) => ({
          ...q,
          x: anchor.x + (q.x - anchor.x) * sx,
          y: anchor.y + (q.y - anchor.y) * sy,
        }));
        if (o.textStyle) o.textStyle.size = size * sy;
        if (o.type === 'ink') o.width = width * Math.sqrt(sx * sy);
      }
      render();
      break;
    }
    case 'selectRegion':
    case 'laser':
      if (distance(g.points.at(-1), p) > 0.05) g.points.push(p);
      break;
    case 'shape':
      break;
    default:
      return false;
  }
  g.last = p;
  drawGesture();
  return true;
}
function previewToolInput(g, layer) {
  if (g.mode === 'shape') {
    layer.append(objNode(draggedShape(g, g.last)));
    return true;
  }
  if (g.mode === 'laser') {
    layer.append(laserPath(g.points));
    return true;
  }
  if (g.mode === 'space') {
    layer.append(
      svg('path', {
        d: 'M-12000 ' + g.last.y + 'h24000',
        stroke: '#138465',
        'stroke-width': 1.6,
        'stroke-dasharray': '6 5',
      })
    );
    return true;
  }
  if (g.mode !== 'selectRegion') return false;
  const pts = g.kind === 'rectangle' ? rectanglePoints(box([g.start, g.last])) : g.points;
  const open = g.kind === 'intersect';
  layer.append(
    svg('path', {
      d: pathData(pts) + (open ? '' : 'Z'),
      fill: open ? 'none' : '#289c791a',
      stroke: '#1b8060',
      'stroke-dasharray': '7 5',
      'stroke-width': 2,
    })
  );
  return true;
}
function finishToolInput(g, e, p) {
  if (!moveToolInput(g, e, p)) return false;
  switch (g.mode) {
    case 'shape': {
      if (toolPrefs.shape === 'grid' && !gridDraft) {
        const end = constrainEnd(g.start, p),
          dx = end.x - g.start.x,
          dy = end.y - g.start.y;
        if (Math.abs(dx) >= 2 && Math.abs(dy) >= 2) {
          gridDraft = { start: g.start, dx, dy, seed: g.seed };
          notify('再拖到网格的另一角');
        }
      } else if (distance(g.start, p) > 0.1 || gridDraft) {
        page().items.push({ ...draggedShape(g, p), id: ++id });
        gridDraft = null;
      }
      break;
    }
    case 'selectRegion':
      selectRegion(g);
      break;
    case 'laser': {
      const line = laserPath(g.points.length > 1 ? g.points : [g.start, translatePoint(p, 0.1, 0)]);
      $('laser-trails').append(line);
      line.addEventListener('animationend', () => line.remove(), { once: true });
      break;
    }
    case 'zoom':
      if (distance(g.screen, boardViewPoint(e)) < 4)
        zoomAt(g.start, g.zoom * (e.shiftKey ? 0.8 : 1.25), g.zoom, g.offset);
      break;
  }
  record(g.before);
  return true;
}
function installToolInput() {
  $('board').addEventListener('dblclick', (e) => {
    if (vertexDraft && ['polygon', 'polyline'].includes(vertexDraft.kind)) {
      e.preventDefault();
      finishVertices();
      return;
    }
    if (model.tool === 'select') {
      const o = objectAt(local(e));
      if (o?.type === 'text') {
        setTool('text');
        beginText(local(e), o);
      }
    }
  });
  document.addEventListener(
    'pointerdown',
    (e) => {
      if (
        editingText &&
        !editingText.el.contains(e.target) &&
        !e.target.closest('#more-tools,.tool-popup,#colors')
      )
        endText(true);
    },
    true
  );
  document.addEventListener('keydown', (e) => {
    if (editingText || e.target.matches('input,textarea,select,[contenteditable=true]')) return;
    if (e.key === 'Enter' && vertexDraft) {
      e.preventDefault();
      finishVertices();
    }
    if (e.key === 'Escape' && (vertexDraft || gridDraft)) cancelVertices();
    if (model.tool !== 'select' || menuOwner) return;
    if ((e.key === 'Delete' || e.key === 'Backspace') && selectedItems().length) {
      e.preventDefault();
      selectionAction('delete');
    }
    if ((e.ctrlKey || e.metaKey) && ['a', 'd'].includes(e.key.toLowerCase())) {
      e.preventDefault();
      selectionAction(e.key.toLowerCase() === 'a' ? 'all' : 'duplicate');
    }
  });
}
