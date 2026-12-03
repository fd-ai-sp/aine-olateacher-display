'use strict';
// The dock has a single anchored popover. Subpages reuse its anchor, including Back and Escape.
const toolPrefs = {
  brush: 'solid',
  brushes: {
    solid: { width: 4.1, builder: 'simple', pressureCurve: 'linear' },
    marker: { width: 12, builder: 'simple', pressureCurve: 'const' },
    textured: { width: 8, builder: 'simple', pressureCurve: 'linear', density: 5, distribution: 'Normal' },
  },
  select: 'single',
  lockAspect: false,
  limitSpaceX: false,
  limitSpaceY: false,
  shape: 'line',
  shapeTab: '基础',
  shapeStyle: 'smooth',
  lineStyle: 'solid',
  lineCap: 'rounded',
  shapeWidth: 4.1,
  ratio: 'free',
  fill: false,
  fillColor: '#d9eade',
  fillStyle: 'hachure',
  hachureAngle: -41,
  highlight: false,
  opacity: 45,
  text: {
    family: 'Microsoft YaHei',
    size: 28,
    bold: false,
    italic: false,
    underline: false,
    strike: false,
    align: 'start',
  },
};
const toolShapes = {
  基础: [
    ['line', '直线'],
    ['arrow', '箭头'],
    ['rectangle', '矩形'],
    ['grid', '网格'],
    ['ellipse', '椭圆'],
    ['foci_ellipse', '焦点椭圆'],
  ],
  坐标: [
    ['coord_system_2d', '二维坐标系'],
    ['coord_system_3d', '三维坐标系'],
    ['quadrant_coord_system_2d', '单象限'],
  ],
  曲线: [
    ['quadbez', '二次贝塞尔'],
    ['cubbez', '三次贝塞尔'],
    ['polyline', '折线'],
    ['polygon', '多边形'],
  ],
};
const toolGlyphs = {
  single: '<path d="m9 4 17 8-8 2-3 8z"/>',
  rectangle: '<rect x="6" y="4" width="24" height="16" rx="2" stroke-dasharray="5 4"/>',
  lasso:
    '<path d="M10 18c-4-2-5-6-3-9 3-7 22-7 22 1 0 8-17 3-16 10"/><circle cx="13" cy="20" r="1.6" fill="currentColor"/>',
  intersect: '<path d="M4 19q8-22 14-8t14-7"/>',
  solid: '<path d="M2 16q9-11 17-4t15-4" stroke-width="2.6"/>',
  marker: '<path d="M2 16q9-11 17-4t15-4" opacity=".5" stroke-width="6.5"/>',
  textured:
    '<defs><pattern id="tool-grain" patternUnits="userSpaceOnUse" width="3.2" height="3.1"><g fill="currentColor" stroke="none"><circle cx=".6" cy=".9" r=".65"/><circle cx="2.1" cy="2.2" r=".8"/><circle cx="2.8" cy=".4" r=".38"/></g></pattern></defs><path d="M2 16q9-11 17-4t15-4" stroke="url(#tool-grain)" stroke-width="6.5"/>',
  foci_ellipse: '<ellipse cx="18" cy="12" rx="15" ry="9"/><ellipse cx="18" cy="12" rx="7" ry="4"/>',
  local: '<path d="M2 12h11m9 0h11" stroke-width="3.5"/>',
  object: '<path d="M20 3H5v16h9" stroke-dasharray="4 3"/><path d="m15 15 10-10 7 7-10 10h-2zM18 12l7 7"/>',
  shape: '<rect x="7" y="3" width="22" height="18" rx="2.5"/>',
  text: '<path d="M6 4h24M18 4v17m-5 0h10" stroke-width="2.7"/>',
  assist: '<path d="m7 18 15-15 4 4-15 15zM26 1v2m4 8h3m-4-7 2-2"/>',
  laser: '<path d="m7 18 13-13 4 4-13 13zM24 1v2m4 8h3m-3-6 2-2"/>',
  pan: '<path d="M10 13V7a1.5 1.5 0 0 1 3 0v5-8a1.5 1.5 0 0 1 3 0v8-9a1.5 1.5 0 0 1 3 0v9-7a1.5 1.5 0 0 1 3 0v8-3a1.5 1.5 0 0 1 3 0v6q0 7-7 7h-2q-4 0-7-5l-3-5q-1-3 2-2z"/>',
  zoom: '<circle cx="16" cy="10" r="7"/><path d="m21 16 7 7M12 10h8m-4-4v8"/>',
  space: '<path d="M8 2h20M8 22h20M18 6v12m-4-8 4-4 4 4m-8 4 4 4 4-4"/>',
  settings:
    '<path d="M3 5h30M3 12h30M3 19h30"/><g fill="var(--chrome)"><circle cx="22" cy="5" r="2.5"/><circle cx="10" cy="12" r="2.5"/><circle cx="22" cy="19" r="2.5"/></g>',
  emoji:
    '<circle cx="18" cy="12" r="9"/><path d="M14 14q4 5 8 0"/><path d="M15 9h.1m6 0h.1" stroke-width="2.5"/>',
};
let menuOwner = null,
  menuPage = '';
function glyph(key) {
  const pic = svg('svg', {
    viewBox: '0 0 36 24',
    'aria-hidden': 'true',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': 1.7,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  });
  pic.innerHTML = toolGlyphs[key];
  return pic;
}
function row(className = 'menu-row') {
  const el = document.createElement('div');
  el.className = className;
  return el;
}
function grid(cols) {
  const el = row('menu-grid');
  el.style.setProperty('--cols', cols);
  return el;
}
function option(label, fn, cls, pressed) {
  const el = button(label, fn, cls);
  el.setAttribute('aria-label', label);
  if (pressed !== undefined) el.setAttribute('aria-pressed', String(pressed));
  return el;
}
function tile(label, icon, action, pressed, marked = false) {
  const el = option(label, action, 'menu-tile' + (marked ? ' marked' : ''), pressed);
  el.prepend(typeof icon === 'string' ? glyph(icon) : icon);
  return el;
}
function field(label, options, current, change) {
  const wrap = row(),
    caption = document.createElement('label'),
    select = document.createElement('select');
  select.setAttribute('aria-label', label);
  caption.textContent = label;
  for (const [value, text] of options)
    select.add(new Option(text, value, false, String(value) === String(current)));
  select.onchange = () => change(select.value);
  wrap.append(caption, select);
  return wrap;
}
function rangeField(label, min, max, value, change, unit = '') {
  const wrap = row(),
    caption = document.createElement('label'),
    control = document.createElement('input'),
    out = document.createElement('output');
  control.type = 'range';
  control.min = min;
  control.max = max;
  control.value = value;
  control.setAttribute('aria-label', label);
  caption.textContent = label;
  out.textContent = value + unit;
  control.oninput = () => {
    change(Number(control.value));
    out.textContent = control.value + unit;
  };
  wrap.append(caption, control, out);
  return wrap;
}
function subLink(label, name, back = false) {
  const b = option(label, () => showToolMenu(name), back ? 'menu-back' : 'menu-field menu-rule');
  b.insertAdjacentHTML(back ? 'afterbegin' : 'beforeend', svgIcon(back ? 'left' : 'right'));
  return b;
}
function colorInput(label, value, change) {
  const el = document.createElement('input');
  el.type = 'color';
  el.value = value;
  el.setAttribute('aria-label', label);
  el.onchange = () => change(el.value);
  return el;
}
function closeToolMenu(focus = false) {
  if (!menuOwner) return;
  const trigger = menuOwner;
  $(trigger.getAttribute('aria-controls')).hidden = true;
  trigger.setAttribute('aria-expanded', 'false');
  menuOwner = null;
  menuPage = '';
  if (focus) trigger.focus({ preventScroll: true });
}
function showToolMenu(name, owner = menuOwner) {
  if (!owner) return;
  if (menuOwner !== owner) closeToolMenu();
  menuOwner = owner;
  menuPage = name;
  const el = $(owner.getAttribute('aria-controls'));
  owner.setAttribute('aria-expanded', 'true');
  const body = row('tool-menu-body');
  el.replaceChildren(body);
  el.dataset.page = name;
  menuPages[name](body);
  el.hidden = false;
  positionToolPopup(el, owner);
}
function useChoice(tool, change) {
  const trigger = menuOwner;
  if (change) change();
  setTool(tool);
  if (trigger) trigger.focus({ preventScroll: true });
  renderSelected();
}
function setInkColor(color) {
  model.color = color;
  document.documentElement.style.setProperty('--current', color);
  updateTextFormat();
  closeToolMenu(true);
}
let fontList;
function boardFonts(select) {
  fontList ??= native('boardFonts').catch(() => []);
  fontList.then((names) => {
    if (!select.isConnected || !Array.isArray(names)) return;
    const existing = new Set(Array.from(select.options, (o) => o.value));
    for (const name of names) if (!existing.has(name)) select.add(new Option(name, name));
    select.value = toolPrefs.text.family;
  });
}
const menuPages = {
  select(el) {
    const g = grid(2);
    for (const [id, label] of [
      ['single', '单选'],
      ['rectangle', '矩形框选'],
      ['lasso', '套索'],
      ['intersect', '划线选择'],
    ])
      g.append(
        tile(
          label,
          id,
          () =>
            useChoice('select', () => {
              toolPrefs.select = id;
            }),
          toolPrefs.select === id,
          true
        )
      );
    el.append(g, subLink('选区操作', 'selectionActions'));
  },
  selectionActions(el) {
    const g = grid(2);
    for (const [key, label] of [
      ['all', '全选'],
      ['none', '取消选择'],
      ['duplicate', '复制选区'],
      ['delete', '删除选区'],
      ['invert', '反转亮度'],
      ['lock', '锁定比例'],
    ]) {
      const b = option(
        label,
        () => {
          selectionAction(key);
          showToolMenu('selectionActions');
        },
        'menu-field',
        key === 'lock' ? toolPrefs.lockAspect : undefined
      );
      b.disabled = !['all', 'lock'].includes(key) && !selectedItems().length;
      g.append(b);
    }
    el.append(subLink('选区操作', 'select', true), g);
  },
  pen(el) {
    const g = grid(3),
      widths = row('menu-row menu-rule'),
      prefs = toolPrefs.brushes[toolPrefs.brush];
    for (const [key, label] of [
      ['solid', '实线笔'],
      ['marker', '马克笔'],
      ['textured', '纹理笔'],
    ])
      g.append(
        tile(
          label,
          key,
          () =>
            useChoice('pen', () => {
              toolPrefs.brush = key;
            }),
          toolPrefs.brush === key
        )
      );
    const title = document.createElement('span');
    title.textContent = '线宽';
    widths.append(title);
    const sizes = { solid: [2, 4.1, 8], marker: [7, 12, 20], textured: [4, 8, 14] }[toolPrefs.brush];
    sizes.forEach((size, i) => {
      const b = option(
        ['细线', '中线', '粗线'][i],
        () => {
          prefs.width = size;
          showToolMenu('pen');
        },
        'choice-key',
        prefs.width === size
      );
      const line = document.createElement('i');
      line.style.height = [2, 4, 7][i] + 'px';
      line.className = 'width-sample';
      b.replaceChildren(line);
      widths.append(b);
    });
    const settings = option('画笔设置', () => showToolMenu('brushSettings'), 'choice-key');
    settings.replaceChildren(glyph('settings'));
    widths.append(settings);
    el.append(g, widths);
  },
  brushSettings(el) {
    const p = toolPrefs.brushes[toolPrefs.brush];
    el.append(
      subLink('画笔设置', 'pen', true),
      rangeField('线宽', 1, 60, p.width, (v) => {
        p.width = v;
      }),
      field(
        '笔迹建模',
        [
          ['simple', '原始'],
          ['curved', '平滑曲线'],
          ['modeled', '模拟笔迹'],
        ],
        p.builder,
        (v) => {
          p.builder = v;
        }
      )
    );
    if (toolPrefs.brush !== 'marker')
      el.append(
        field(
          '压感曲线',
          [
            ['const', '固定'],
            ['linear', '线性'],
            ['sqrt', '平方根'],
            ['cbrt', '立方根'],
            ['pow2', '平方'],
            ['pow3', '立方'],
          ],
          p.pressureCurve,
          (v) => {
            p.pressureCurve = v;
          }
        )
      );
    if (toolPrefs.brush === 'textured')
      el.append(
        rangeField('纹理密度', 1, 100, p.density, (v) => {
          p.density = v;
        }),
        field(
          '颗粒分布',
          [
            ['Normal', '正态'],
            ['Uniform', '均匀'],
            ['Exponential', '向内集中'],
            ['ReverseExponential', '向外集中'],
          ],
          p.distribution,
          (v) => {
            p.distribution = v;
          }
        )
      );
  },
  color(el) {
    const title = document.createElement('p');
    title.className = 'pop-label';
    title.textContent = '笔色';
    const colors = row('choice');
    for (const [name, value] of [
      ['墨黑', inkColor],
      ['松绿', '#177a5c'],
      ['蓝色', '#2c6594'],
      ['赭红', '#ad563b'],
      ['金黄', '#d99a12'],
    ]) {
      const b = option(name, () => setInkColor(value), 'color-option', value === model.color),
        dot = document.createElement('i');
      dot.style.background = value;
      b.replaceChildren(dot);
      colors.append(b);
    }
    const custom = document.createElement('label');
    custom.className = 'custom-color';
    custom.textContent = '+';
    custom.title = '自选笔色';
    custom.append(colorInput('自选笔色', model.color, setInkColor));
    colors.append(custom);
    el.append(title, colors);
  },
  eraser(el) {
    const g = grid(2);
    for (const [key, label] of [
      ['local', '分段擦'],
      ['object', '整对象擦'],
    ]) {
      const b = tile(
        label,
        key,
        () =>
          useChoice('eraser', () => {
            model.eraserMode = key;
            $('eraser').title = '橡皮 · ' + label;
          }),
        model.eraserMode === key,
        true
      );
      b.dataset.eraseMode = key;
      g.append(b);
    }
    el.append(g);
  },
  more(el) {
    const g = grid(3);
    for (const [key, label] of [
      ['shape', '形状'],
      ['text', '文字'],
      ['assist', '辅助'],
    ]) {
      g.append(
        tile(label, key, () => {
          const owner = menuOwner;
          if (key === 'text') setTool('text');
          showToolMenu(key, owner);
        })
      );
    }
    el.append(g);
  },
  shape(el) {
    el.append(subLink('形状', 'more', true));
    const tabs = row(),
      shapes = grid(3);
    for (const tab of Object.keys(toolShapes))
      tabs.append(
        option(
          tab,
          () => {
            toolPrefs.shapeTab = tab;
            showToolMenu('shape');
          },
          'choice-key',
          toolPrefs.shapeTab === tab
        )
      );
    for (const [key, label] of toolShapes[toolPrefs.shapeTab]) {
      const icon = key === 'foci_ellipse' ? glyph(key) : figureGlyph(catalogByKey.get(key), true);
      shapes.append(
        tile(
          label,
          icon,
          () => {
            useChoice('shape', () => {
              toolPrefs.shape = key;
            });
            const hint = key === 'grid' ? '先拖出一个格子，再拖出整个网格' : shapeHints[key];
            if (hint) notify(hint);
          },
          model.tool === 'shape' && toolPrefs.shape === key
        )
      );
    }
    el.append(tabs, shapes, subLink('样式', 'shapeStyle'));
  },
  shapeStyle(el) {
    const prefs = toolPrefs,
      rough = prefs.shapeStyle === 'rough';
    el.append(
      subLink('样式', 'shape', true),
      field(
        '笔触',
        [
          ['smooth', '平滑'],
          ['rough', '手绘'],
        ],
        prefs.shapeStyle,
        (v) => {
          prefs.shapeStyle = v;
          showToolMenu('shapeStyle');
        }
      ),
      rangeField('线宽', 1, 32, prefs.shapeWidth, (v) => {
        prefs.shapeWidth = v;
      }),
      field(
        '比例约束',
        [
          ['free', '自由'],
          ['1:1', '1∶1'],
          ['3:2', '3∶2'],
          ['golden', '黄金比例'],
          ['horizontal', '水平'],
          ['vertical', '垂直'],
        ],
        prefs.ratio,
        (v) => {
          prefs.ratio = v;
        }
      )
    );
    if (!rough)
      el.append(
        field(
          '线型',
          [
            ['solid', '实线'],
            ['dotted', '点线'],
            ['dashed_narrow', '短间距虚线'],
            ['dashed_equidistant', '等距虚线'],
            ['dashed_wide', '宽间距虚线'],
          ],
          prefs.lineStyle,
          (v) => {
            prefs.lineStyle = v;
          }
        ),
        field(
          '端点',
          [
            ['rounded', '圆头'],
            ['straight', '平头'],
          ],
          prefs.lineCap,
          (v) => {
            prefs.lineCap = v;
          }
        )
      );
    const fills = row(),
      toggle = option(
        '填充',
        () => {
          prefs.fill = !prefs.fill;
          showToolMenu('shapeStyle');
        },
        'menu-field',
        prefs.fill
      );
    fills.append(
      toggle,
      colorInput('填充颜色', prefs.fillColor, (v) => {
        prefs.fillColor = v;
        prefs.fill = true;
        showToolMenu('shapeStyle');
      })
    );
    el.append(fills);
    if (rough && prefs.fill)
      el.append(
        field(
          '填充样式',
          [
            ['solid', '实色'],
            ['hachure', '排线'],
            ['crosshatch', '交叉线'],
            ['zig_zag', '锯齿'],
            ['zig_zag_line', '锯齿线'],
            ['dots', '点阵'],
            ['dashed', '虚线'],
          ],
          prefs.fillStyle,
          (v) => {
            prefs.fillStyle = v;
          }
        ),
        rangeField(
          '排线角度',
          -90,
          90,
          prefs.hachureAngle,
          (v) => {
            prefs.hachureAngle = v;
          },
          '°'
        )
      );
    el.append(
      option(
        '荧光模式',
        () => {
          prefs.highlight = !prefs.highlight;
          showToolMenu('shapeStyle');
        },
        'menu-field',
        prefs.highlight
      )
    );
    if (prefs.highlight)
      el.append(
        rangeField(
          '不透明度',
          1,
          100,
          prefs.opacity,
          (v) => {
            prefs.opacity = v;
          },
          '%'
        )
      );
  },
  text(el) {
    const t = toolPrefs.text,
      fonts = row(),
      emphasis = row(),
      alignment = row('menu-row menu-rule');
    const change = (key, value) => {
      t[key] = value;
      updateTextFormat();
    };
    function selector(label, values, value, key) {
      const select = field(label, values, value, (v) =>
        change(key, key === 'size' ? Number(v) : v)
      ).lastChild;
      fonts.append(select);
      if (key === 'family') boardFonts(select);
    }
    selector(
      '字体',
      [
        ['Microsoft YaHei', '微软雅黑'],
        ['SimSun', '宋体'],
        ['KaiTi', '楷体'],
        ['Arial', 'Arial'],
        ['Georgia', 'Georgia'],
        ['Consolas', 'Consolas'],
      ],
      t.family,
      'family'
    );
    selector(
      '字号',
      [16, 20, 24, 28, 32, 40, 48, 64, 80].map((v) => [v, v]),
      t.size,
      'size'
    );
    for (const [key, label, mark] of [
      ['bold', '粗体', '<b>B</b>'],
      ['italic', '斜体', '<i>I</i>'],
      ['underline', '下划线', '<u>U</u>'],
      ['strike', '删除线', '<s>S</s>'],
    ]) {
      const b = option(
        label,
        () => {
          change(key, !t[key]);
          showToolMenu('text');
        },
        'choice-key',
        t[key]
      );
      b.innerHTML = mark;
      b.style.fontSize = '20px';
      emphasis.append(b);
    }
    for (const [key, label] of [
      ['start', '左对齐'],
      ['center', '居中'],
      ['end', '右对齐'],
      ['fill', '两端对齐'],
    ]) {
      const b = option(
        label,
        () => {
          change('align', key);
          showToolMenu('text');
        },
        'choice-key',
        t.align === key
      );
      const x = { start: 3, center: 6, end: 9, fill: 3 }[key],
        len = key === 'fill' ? 18 : 12;
      b.innerHTML =
        '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M3 4h18M' +
        x +
        ' 9h' +
        len +
        'M3 14h18M' +
        x +
        ' 19h' +
        len +
        '"/></svg>';
      alignment.append(b);
    }
    const emoji = option('表情符号', () => showToolMenu('emoji'), 'choice-key');
    emoji.replaceChildren(glyph('emoji'));
    alignment.append(emoji);
    el.append(subLink('文字', 'more', true), fonts, emphasis, alignment);
  },
  emoji(el) {
    const g = grid(4);
    for (const symbol of ['🙂', '⭐', '👍', '👏', '✅', '💡', '🎯', '📚'])
      g.append(
        option(
          symbol,
          () => {
            insertTextSymbol(symbol);
            closeToolMenu();
          },
          'choice-key'
        )
      );
    el.append(subLink('表情符号', 'text', true), g);
  },
  assist(el) {
    const g = grid(2);
    for (const [key, label] of [
      ['laser', '激光笔'],
      ['pan', '平移'],
      ['zoom', '缩放'],
      ['space', '纵向留白'],
    ])
      g.append(
        tile(
          label,
          key,
          () => {
            if (key === 'space' && model.tool === 'space') showToolMenu('spaceOptions');
            else useChoice(key);
          },
          model.tool === key
        )
      );
    el.append(subLink('辅助', 'more', true), g);
  },
  spaceOptions(el) {
    el.append(subLink('纵向留白', 'assist', true));
    for (const [key, label] of [
      ['limitSpaceY', '限定上下页边界'],
      ['limitSpaceX', '限定左右页边界'],
    ]) {
      el.append(
        option(
          label,
          () => {
            toolPrefs[key] = !toolPrefs[key];
            showToolMenu('spaceOptions');
          },
          'menu-field',
          toolPrefs[key]
        )
      );
    }
  },
};
function installToolMenus() {
  for (const trigger of document.querySelectorAll('.dock [data-menu]'))
    trigger.onclick = (event) => {
      const name = trigger.dataset.menu,
        closing = menuOwner === trigger;
      if (trigger.dataset.tool && model.tool !== trigger.dataset.tool) setTool(trigger.dataset.tool);
      if (closing) {
        closeToolMenu(true);
        return;
      }
      cancelCandidate();
      showToolMenu(name, trigger);
      if (event.detail === 0)
        $(trigger.getAttribute('aria-controls')).querySelector('[aria-pressed=true], button')?.focus();
    };
  document.addEventListener(
    'pointerdown',
    (e) => {
      if (menuOwner && !menuOwner.contains(e.target) && !e.target.closest('.tool-popup')) closeToolMenu();
    },
    true
  );
  window.addEventListener('resize', () => {
    if (menuOwner) positionToolPopup($(menuOwner.getAttribute('aria-controls')), menuOwner);
  });
}
