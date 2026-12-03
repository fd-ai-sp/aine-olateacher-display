// This fixture exits before the classroom opens. Only the executor transport points at the test cloud.
const [repository, origin, folder, image] = process.argv.slice(2);
const { registerLibraryHandlers, createCloudUploader } = await import(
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
};
const handlers = new Map();
registerLibraryHandlers({ register: (key, handler) => handlers.set(key, handler) },
  { executor, uploadFile: createCloudUploader({ executor }) });
const data = Uint8Array.from(Buffer.from(image, 'base64'));
const result = await handlers.get('library:upload-cloud-drive-files')({
  parentId: folder,
  files: [{ name: '课堂题图.png', mimeType: 'image/png', size: data.length, data: data.buffer }],
});
if (!result.ok || result.data[0]?.name !== '课堂题图.png') throw new Error('PC upload did not create a drive node');
