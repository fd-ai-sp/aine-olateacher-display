// Only the PC executor transport points to the disposable cloud.
import { createHash } from 'node:crypto';

const [repository, origin, id, payload, action = 'upload'] = process.argv.slice(2);
const { registerLibraryHandlers, createCloudUploader, createCloudFetcher } = await import(
  new URL('electron/main/rpc/library-handlers.ts', repository)
);

async function post(path, body, headers = {}) {
  const response = await fetch(origin + path, {
    method: 'POST', headers: { Authorization: 'Bearer fixture-chen', ...headers }, body,
  });
  if (!response.ok) throw new Error('Test drive HTTP ' + response.status);
  return response.json();
}

const executor = {
  async request(path, { body: { file } }) {
    const form = new FormData();
    form.append('file', new Blob([file.data], { type: file.contentType }), file.filename);
    return post(path, form);
  },
  postJson(path, data) { return post(path, JSON.stringify(data), { 'Content-Type': 'application/json' }); },
  async getBytes(path) {
    const response = await fetch(origin + path, { headers: { Authorization: 'Bearer fixture-chen' } });
    if (!response.ok) throw new Error('Test drive HTTP ' + response.status);
    return { buffer: Buffer.from(await response.arrayBuffer()), mimeType: response.headers.get('Content-Type') };
  },
};
const handlers = new Map();
registerLibraryHandlers({ register: (key, handler) => handlers.set(key, handler) },
  { executor, uploadFile: createCloudUploader({ executor }), fetchCloudBytes: createCloudFetcher({ executor }) });
if (action === 'download') {
  const result = await handlers.get('library:download-files')({ fileIds: [id] });
  const file = result.data[0];
  if (!result.ok || !file?.name.endsWith('.rnote') ||
      createHash('sha256').update(Buffer.from(file.data)).digest('hex') !== payload) {
    throw new Error('PC did not download the edited board bytes');
  }
} else {
  const data = Uint8Array.from(Buffer.from(payload, 'base64'));
  const result = await handlers.get('library:upload-cloud-drive-files')({
    parentId: id,
    files: [{ name: '课堂题图.png', mimeType: 'image/png', size: data.length, data: data.buffer }],
  });
  if (!result.ok || result.data[0]?.name !== '课堂题图.png') throw new Error('PC upload did not create a drive node');
}
