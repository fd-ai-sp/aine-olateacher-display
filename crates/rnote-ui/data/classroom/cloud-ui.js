'use strict';
// One classroom session owns the visible directory. Login proof and access tokens remain native.
let classroomAccount = null,
  currentLogin = null,
  accountTimer = 0;
let driveItems = [],
  driveFolders = [],
  driveRevision = 0,
  driveMessage = '',
  filter = 'all';
let savingBoardBinding = null;

function cancelClassroomLogin() {
  const view = currentLogin;
  currentLogin = null;
  if (!view) return;
  clearTimeout(view.timer);
  void native('cloudCancel', { requestId: view.id }).catch(() => {});
}
function applyClassroomAccount(account) {
  if (account?.binding !== classroomAccount?.binding) {
    driveRevision++;
    driveItems = [];
    driveFolders = [];
    driveMessage = '';
    filter = 'all';
    clearTimeout(accountTimer);
    if (account)
      accountTimer = setTimeout(
        () => void checkClassroomAccount(),
        Math.max(1, account.expiresIn) * 1000 + 100,
      );
  }
  classroomAccount = account;
  $('pair').querySelector('.lamp').style.background = account ? '' : '#949e96';
  $('pair').title = account ? '课堂连接 · 已登录' : '课堂连接';
  const save = $('save-board-cloud');
  if (save) updateCloudBoardSaveAction(save);
  listFiles();
}
async function checkClassroomAccount() {
  const binding = classroomAccount?.binding;
  try {
    const account = await native('cloudStatus');
    if (classroomAccount?.binding !== binding) return;
    if (binding && !account) closeModal();
    applyClassroomAccount(account);
  } catch (err) {
    report(err);
  }
}
async function refreshDrive() {
  const rev = ++driveRevision,
    binding = classroomAccount?.binding;
  if (!binding) {
    listFiles();
    return;
  }
  driveMessage = '正在读取云盘…';
  driveItems = [];
  listFiles();
  try {
    const files = await native('cloudList', { binding, parentId: driveFolders.at(-1)?.id || '' });
    if (rev !== driveRevision || binding !== classroomAccount?.binding) return;
    driveItems = files;
    driveMessage = '';
    listFiles();
  } catch (err) {
    if (rev !== driveRevision || binding !== classroomAccount?.binding) return;
    driveMessage = err.message || '读取失败，请刷新重试';
    listFiles();
    void checkClassroomAccount();
  }
}
function fileKind(file) {
  if (file.nodeType === 'folder') return 'folder';
  if (file.nodeType === 'doc') return 'text';
  if (/\.rnote$/i.test(file.name)) return 'board';
  if (file.mime?.startsWith('image/') || /\.(png|jpe?g|webp|gif|bmp)$/i.test(file.name)) return 'image';
  return /\.html?$/i.test(file.name) ? 'html' : 'doc';
}
function listFiles() {
  const list = $('file-list'),
    nav = document.querySelector('.drive-nav');
  list.replaceChildren();
  nav.hidden = !classroomAccount;
  document.querySelector('#drawer .filter').hidden = !classroomAccount;
  document.querySelector('#library .pill-count').textContent = driveItems.filter(
    (f) => f.nodeType !== 'folder',
  ).length;
  if (!classroomAccount) {
    const empty = document.createElement('div');
    empty.className = 'drive-login';
    empty.append(paragraph('登录后即可查看备课时上传的资料。'), button('去登录', showPair, 'act primary'));
    list.append(empty);
    return;
  }
  $('cloud-up').hidden = !driveFolders.length;
  $('cloud-up').onclick = () => {
    driveFolders.pop();
    void refreshDrive();
  };
  $('cloud-folder').textContent = driveFolders.at(-1)?.name || '全部文件';
  $('cloud-refresh').onclick = () => void refreshDrive();
  document
    .querySelectorAll('#drawer [data-filter]')
    .forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.filter === filter)));
  if (driveMessage) {
    list.append(paragraph(driveMessage));
    return;
  }
  const matches = driveItems.filter(
    (f) => f.nodeType === 'folder' || filter === 'all' || (fileKind(f) === 'image') === (filter === 'image'),
  );
  if (!matches.length)
    list.append(
      paragraph(
        driveFolders.length || filter !== 'all'
          ? '此处暂无资料'
          : '云盘暂无资料，可在欧拉老师的「云端文件」上传。',
      ),
    );
  for (const f of matches) {
    const kind = fileKind(f),
      row = document.createElement('article');
    row.className = 'item';
    const badge = document.createElement('span');
    badge.className =
      'file-icon ' + (kind === 'image' || kind === 'folder' ? kind : kind === 'html' ? 'html' : 'pdf');
    badge.innerHTML = svgIcon(
      kind === 'folder' ? 'folder' : kind === 'image' ? 'image' : kind === 'html' ? 'html' : kind === 'board' ? 'monitor' : 'pdf',
    );
    if (kind === 'folder') {
      badge.setAttribute('aria-hidden', 'true');
      const folder = button(
        '',
        () => {
          driveFolders.push(f);
          void refreshDrive();
        },
        'cloud-folder',
      );
      folder.append(badge, document.createTextNode(f.name));
      row.append(folder);
    } else {
      const title = document.createElement('div');
      title.className = 'row-title';
      const info = document.createElement('div'),
        name = document.createElement('strong'),
        detail = document.createElement('small');
      name.textContent = f.name;
      const time = new Date(f.updatedAt || NaN);
      detail.textContent = Number.isNaN(time.valueOf()) ? '' : time.toLocaleDateString('zh-CN');
      info.append(name, detail);
      title.append(badge, info);
      const actions = document.createElement('div');
      actions.className = 'item-actions';
      if (kind !== 'board') actions.append(button('打开', () => void openCloudFile(f)));
      if (kind === 'image') actions.append(button('插入白板', () => void insertCloudImage(f), 'act primary'));
      else actions.append(button('另存为', () => void saveCloudFile(f)));
      row.append(title, actions);
    }
    list.append(row);
  }
}

function updateCloudBoardSaveAction(action) {
  action.disabled = !classroomAccount || savingBoardBinding === classroomAccount.binding;
  action.title = classroomAccount ? '' : '请先在课堂连接登录';
}
function cloudBoardSaveAction() {
  const action = button('另存到云盘', showSaveBoard);
  action.id = 'save-board-cloud';
  updateCloudBoardSaveAction(action);
  return action;
}
function drivePathLabel(folders) {
  return ['我的云盘', ...folders.map((folder) => folder.name)].join(' / ');
}

// Folder selection keeps its own path so browsing here leaves the resource drawer in place.
function showBoardFolderPicker(binding, folders, done) {
  let path = folders;
  let revision = 0;
  const picker = document.createElement('section');
  const location = paragraph('');
  const contents = document.createElement('div');
  contents.className = 'cloud-board-folders';
  const up = button('上一级', () => {
    path = path.slice(0, -1);
    void refresh();
  });
  const choose = button('选择此位置', () => done(path), 'act primary');
  const actions = document.createElement('div');
  actions.className = 'pop-actions';
  actions.append(choose, button('取消选择', () => done(null)));
  picker.append(location, up, contents, actions);

  async function refresh() {
    const request = ++revision;
    location.textContent = drivePathLabel(path);
    up.hidden = path.length === 0;
    choose.disabled = true;
    const status = paragraph('正在读取文件夹…');
    contents.replaceChildren(status);
    try {
      const files = await native('cloudList', { binding, parentId: path.at(-1)?.id ?? '' });
      if (request !== revision || !picker.isConnected || binding !== classroomAccount?.binding) return;
      const entries = files.filter((file) => file.nodeType === 'folder');
      contents.replaceChildren(...entries.map((folder) =>
        button(folder.name, () => {
          path = [...path, folder];
          void refresh();
        }, 'cloud-folder'),
      ));
      if (!entries.length) contents.append(paragraph('此处没有子文件夹'));
      choose.disabled = false;
    } catch (err) {
      if (request !== revision || !picker.isConnected) return;
      status.textContent = err.message;
      contents.append(button('重试', () => void refresh()));
      void checkClassroomAccount();
    }
  }
  return { picker, refresh };
}

function showSaveBoard() {
  const binding = classroomAccount?.binding;
  if (!binding || savingBoardBinding === binding) return;
  const body = showModal('另存到云盘');
  const form = document.createElement('form');
  form.className = 'cloud-form';
  const [label, input] = fieldInput('文件名', 'text', 'off');
  const timestamp = new Date().toLocaleString('zh-CN', { hour12: false }).replace(/[/:]/g, '-');
  input.value = '随堂板书 ' + timestamp + '.rnote';
  input.maxLength = 200;
  let destination = null;
  const location = paragraph('我的云盘 / 我的白板');
  location.className = 'cloud-board-location';
  const navigate = button('选择位置', () => {
    const { picker, refresh } = showBoardFolderPicker(binding, destination ?? [], (path) => {
      if (path) destination = path;
      location.textContent = destination ? drivePathLabel(destination) : '我的云盘 / 我的白板';
      useDefault.hidden = !destination;
      picker.remove();
      form.hidden = false;
      navigate.focus();
    });
    form.hidden = true;
    body.append(picker);
    void refresh();
  });
  navigate.type = 'button';
  const useDefault = button('使用默认位置', () => {
    destination = null;
    location.textContent = '我的云盘 / 我的白板';
    useDefault.hidden = true;
    navigate.focus();
  });
  useDefault.type = 'button';
  useDefault.hidden = true;
  const error = paragraph('');
  error.setAttribute('role', 'alert');
  error.className = 'cloud-error';
  error.hidden = true;
  const save = document.createElement('button');
  save.type = 'submit';
  save.textContent = '保存';
  save.className = 'act primary';
  form.append(label, location, navigate, useDefault, error, save);
  body.append(form);
  input.focus();
  form.onsubmit = async (event) => {
    event.preventDefault();
    if (binding !== classroomAccount?.binding || savingBoardBinding === binding) return;
    const typed = input.value.trim();
    if (!typed) {
      error.textContent = '请输入文件名';
      error.hidden = false;
      return;
    }
    const name = /\.rnote$/i.test(typed) ? typed : typed + '.rnote';
    savingBoardBinding = binding;
    error.hidden = true;
    save.disabled = navigate.disabled = useDefault.disabled = true;
    save.textContent = '正在保存…';
    try {
      await native('cloudSaveBoard', {
        ...boardDocumentArgs(), binding, name,
        parentId: destination ? destination.at(-1)?.id ?? '' : null,
      });
      if (binding !== classroomAccount?.binding) return;
      if (form.isConnected) closeModal();
      notify('板书已另存到云盘');
      if (!$('drawer').hidden) void refreshDrive();
    } catch (err) {
      if (binding !== classroomAccount?.binding) return;
      error.textContent = err.message;
      error.hidden = false;
      void checkClassroomAccount();
    } finally {
      if (savingBoardBinding === binding) savingBoardBinding = null;
      const action = $('save-board-cloud');
      if (action) updateCloudBoardSaveAction(action);
      save.disabled = navigate.disabled = useDefault.disabled = false;
      save.textContent = '保存';
    }
  };
}
async function saveCloudFile(f) {
  try {
    const saved = await native('cloudSaveAs', { id: f.id, name: f.name, binding: classroomAccount?.binding });
    if (saved) notify('资料已保存');
  } catch (err) {
    report(err);
  }
}
async function insertCloudImage(f) {
  const binding = classroomAccount?.binding;
  try {
    const { asset } = await native('cloudInsert', { id: f.id, binding });
    if (binding === classroomAccount?.binding) await insertPicture({ id: asset, binding });
  } catch (err) {
    report(err);
  }
}
async function openCloudFile(f) {
  const binding = classroomAccount?.binding,
    body = showModal(f.name),
    status = paragraph('正在打开云盘资料…');
  body.append(status);
  try {
    const result = await native('cloudRead', { id: f.id, binding });
    if (classroomAccount?.binding !== binding || !status.isConnected) return;
    body.replaceChildren();
    if (result.kind === 'external') {
      closeModal();
      return;
    }
    if (result.kind === 'image') {
      const img = new Image();
      img.src = result.src;
      img.className = 'preview-thumb';
      img.alt = f.name;
      body.append(
        img,
        button('插入白板', () => void insertCloudImage(f), 'act primary'),
      );
    } else if (result.kind === 'html') {
      const frame = document.createElement('iframe');
      frame.setAttribute('sandbox', '');
      frame.title = f.name;
      frame.style.cssText = 'width:100%;height:min(55vh,480px);border:0';
      frame.srcdoc =
        '<meta http-equiv="Content-Security-Policy" content="default-src &#39;none&#39;; style-src &#39;unsafe-inline&#39;; img-src data:; base-uri &#39;none&#39;; form-action &#39;none&#39;">' +
        result.text;
      body.append(frame);
    } else {
      const pre = document.createElement('pre');
      pre.className = 'cloud-text';
      pre.textContent = result.text;
      body.append(pre);
    }
  } catch (err) {
    if (!status.isConnected) return;
    status.textContent = err.message;
    body.append(button('另存为', () => void saveCloudFile(f)));
    void checkClassroomAccount();
  }
}
function finishLogin(view, account) {
  if (currentLogin !== view) return;
  clearTimeout(view.timer);
  currentLogin = null;
  closeModal();
  applyClassroomAccount(account);
  openDrawer(true);
  notify('已连接我的云盘');
}
function showAccount(body) {
  const account = classroomAccount;
  const card = document.createElement('div');
  card.className = 'account-card';
  const name = document.createElement('strong');
  name.textContent = account.name;
  card.append(name);
  if (account.username) card.append(paragraph('账号  ' + account.username));
  if (account.platform) card.append(paragraph('所属平台  ' + account.platform));
  card.append(paragraph('已绑定我的云盘'));
  const out = button('退出登录', async () => {
    out.disabled = true;
    const leaving = native('cloudLogout', { binding: account.binding });
    applyClassroomAccount(null);
    try {
      await leaving;
    } catch (err) {
      report(err);
    }
    if (out.isConnected) showPair();
  });
  body.append(
    card,
    button(
      '打开我的云盘',
      () => {
        closeModal();
        openDrawer(true);
      },
      'act primary',
    ),
    out,
  );
}
function fieldInput(label, type, autocomplete) {
  const wrapper = document.createElement('label'),
    input = document.createElement('input');
  input.type = type;
  input.autocomplete = autocomplete;
  input.required = true;
  wrapper.append(document.createTextNode(label), input);
  return [wrapper, input];
}
function usernameForm(view, content) {
  const form = document.createElement('form');
  form.className = 'cloud-form';
  form.autocomplete = 'off';
  const [userLabel, user] = fieldInput('用户名', 'text', 'off'),
    [passLabel, password] = fieldInput('密码', 'password', 'off');
  user.maxLength = 45;
  password.maxLength = 4096;
  const choice = document.createElement('label'),
    platforms = document.createElement('select');
  choice.append(document.createTextNode('所属平台'), platforms);
  choice.hidden = true;
  const error = paragraph('');
  error.setAttribute('role', 'alert');
  error.className = 'cloud-error';
  error.hidden = true;
  const submit = button('登录', () => {}, 'act primary');
  submit.type = 'submit';
  let candidates = [],
    forName = '';
  user.addEventListener('input', () => {
    forName = '';
    choice.hidden = true;
    candidates = [];
  });
  form.addEventListener('input', () => {
    error.hidden = true;
  });
  form.append(userLabel, passLabel, choice, error, submit);
  content.replaceChildren(form);
  form.onsubmit = async (event) => {
    event.preventDefault();
    if (submit.disabled) return;
    const username = user.value.trim(),
      secret = password.value;
    if (!username || !secret) return;
    submit.disabled = true;
    user.disabled = true;
    password.disabled = true;
    error.hidden = true;
    try {
      await view.ready;
      if (currentLogin !== view) return;
      if (forName !== username) {
        candidates = await native('cloudPlatforms', { requestId: view.id, username });
        if (currentLogin !== view) return;
        if (!candidates.length) throw new Error('请核对用户名和密码');
        forName = username;
        platforms.replaceChildren(
          ...candidates.map((p, i) => new Option(p.platformName || '所属平台', String(i))),
        );
        if (candidates.length > 1) {
          choice.hidden = false;
          platforms.focus();
          return;
        }
      }
      const p = candidates[Number(platforms.value) || 0];
      const result = await native('cloudAuthorize', {
        requestId: view.id,
        username,
        password: secret,
        loginDomainId: p.loginDomainId,
        tenantId: p.tenantId,
        platform: p.platformName,
      });
      if (currentLogin !== view) return;
      password.value = '';
      if (result.status === 'passwordChangeRequired') {
        error.textContent = '首次登录需要在欧拉老师授权页修改密码。';
        error.hidden = false;
        const reset = button('前往授权页', () =>
          native('cloudOpenLogin', { requestId: view.id }).catch(report),
        );
        form.append(reset);
        void pollQr(view, (err) => {
          error.textContent = err.message;
          error.hidden = false;
        });
        return;
      }
      if (result.status !== 'approved') throw new Error('账号授权未完成，请重试');
      const authenticated = await native('cloudPoll', { requestId: view.id });
      if (authenticated.account) finishLogin(view, authenticated.account);
      else throw new Error('授权正在处理，请稍后重试');
    } catch (err) {
      if (currentLogin === view) {
        error.textContent = err.message || '登录失败，请重试';
        error.hidden = false;
      }
    } finally {
      if (currentLogin === view) {
        submit.disabled = false;
        password.disabled = false;
        user.disabled = false;
      }
    }
  };
}
async function pollQr(view, onFail) {
  if (currentLogin !== view) return;
  try {
    if (Date.now() >= view.expires) throw new Error('二维码已过期');
    const result = await native('cloudPoll', { requestId: view.id });
    if (currentLogin !== view) return;
    if (result.account) {
      finishLogin(view, result.account);
      return;
    }
    view.timer = setTimeout(
      () => void pollQr(view, onFail),
      view.delay * (result.status === 'slow_down' ? 2 : 1),
    );
  } catch (err) {
    if (currentLogin === view) onFail(err);
  }
}
function showPair() {
  const body = showModal('课堂连接');
  $('modal').classList.add('pair-layer');
  if (classroomAccount) {
    showAccount(body);
    return;
  }
  const room = document.createElement('div');
  room.className = 'pair-room';
  room.innerHTML = svgIcon('monitor');
  room.append(document.createTextNode('欧拉老师云盘'));
  const tabs = document.createElement('div');
  tabs.className = 'pair-tabs';
  tabs.setAttribute('aria-label', '登录方式');
  const content = document.createElement('div');
  function change(tab) {
    cancelClassroomLogin();
    const view = { id: crypto.randomUUID(), timer: 0, delay: 2000, expires: 0, ready: null };
    currentLogin = view;
    for (const b of tabs.children) b.setAttribute('aria-pressed', String(b.dataset.tab === tab));
    const failed = (err) => {
      if (currentLogin !== view) return;
      const error = paragraph(err.message || '登录服务暂不可用');
      error.className = 'cloud-error';
      error.setAttribute('role', 'alert');
      content.replaceChildren(
        error,
        button(tab === 'qr' ? '刷新二维码' : '重试', () => change(tab), 'act primary'),
      );
    };
    content.replaceChildren(paragraph('正在连接欧拉云端…'));
    view.ready = native('cloudStart', { requestId: view.id });
    if (tab === 'user') usernameForm(view, content);
    view.ready
      .then((qr) => {
        if (currentLogin !== view) return;
        view.expires = Date.now() + qr.expiresIn * 1000;
        view.delay = qr.interval * 1000;
        if (tab !== 'qr') return;
        const tile = svg('svg', {
          viewBox: '0 0 ' + qr.size + ' ' + qr.size,
          class: 'qr-tile',
          role: 'img',
          'aria-label': '课堂登录二维码',
          'shape-rendering': 'crispEdges',
        });
        tile.append(svg('path', { d: qr.path, fill: '#000' }));
        const caption = paragraph('用欧拉老师移动端扫码');
        caption.className = 'scan-caption';
        content.replaceChildren(tile, caption);
        view.timer = setTimeout(() => void pollQr(view, failed), view.delay);
      })
      .catch(failed);
  }
  for (const [tab, label] of [
    ['qr', '扫码登录'],
    ['user', '用户名登录'],
  ]) {
    const b = button(label, () => change(tab));
    b.dataset.tab = tab;
    tabs.append(b);
  }
  body.append(room, tabs, content);
  change('qr');
}
