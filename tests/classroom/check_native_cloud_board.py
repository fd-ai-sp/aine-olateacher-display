"""Run the native GTK integration test using a loopback classroom account."""
import argparse
from http.server import ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time
from urllib.parse import parse_qs, urlsplit
from urllib.request import urlopen

from check_cloud_login import Cloud, FOLDER, TENANT, USERS, WHITEBOARDS

REPO = Path(__file__).resolve().parents[2]

class NativeCloud(Cloud):
    def end_headers(self):
        # The HTTP/1.0 fixture closes its sockets after each response.
        self.send_header("Connection", "close")
        super().end_headers()

    def check_board_snapshot(self, snapshot):
        assert any(stroke.get("value") for stroke in snapshot["stroke_components"])

def start_fixture():
    server = ThreadingHTTPServer(("127.0.0.1", 0), NativeCloud)
    server.attempts = {}
    server.pc_image = server.pc_bytes = None
    item_id = "1900000000000000015"
    file_url = f"/api/resource/uploads/files/whiteboards/{item_id}.rnote"
    content = (REPO / "misc/file-tests/v0-15-0-test.rnote").read_bytes()
    server.whiteboard_files = {file_url: (item_id, content)}
    server.whiteboard_nodes = [{
        "id": item_id, "ownerId": USERS["chen"][0], "tenantId": TENANT,
        "name": "云盘三角形.rnote", "nodeType": "file", "parentId": "",
        "mimeType": "application/octet-stream", "fileSize": len(content),
        "fileUrl": file_url, "updatedAt": "2026-12-04T08:00:00Z",
    }]
    server.whiteboard_nodes.extend({
        "id": str(1900000000000000100 + index), "ownerId": USERS["chen"][0], "tenantId": TENANT,
        "name": f"课堂资料{index:02d}" + ("LongFolderName" * 10 if index == 12 else ""),
        "nodeType": "folder", "parentId": "", "updatedAt": "2026-12-04T08:00:00Z",
    } for index in range(1, 13))
    server.fail_next_whiteboard = False
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server

def approve_from_preview(server, preview, scale):
    import cv2
    import numpy as np

    pixels = cv2.imdecode(np.fromfile(preview, np.uint8), cv2.IMREAD_GRAYSCALE)
    height, width = pixels.shape
    pixels = pixels[
        height // 2 - 130 * scale:height // 2 + 238 * scale,
        width // 2 - 172 * scale:width // 2 + 172 * scale,
    ]
    url, bounds, _ = cv2.QRCodeDetector().detectAndDecode(pixels)
    assert url, "the login screenshot must decode as a QR code"
    parsed = urlsplit(url)
    assert parsed.scheme == "http" and parsed.netloc == f"127.0.0.1:{server.server_port}"
    code, = parse_qs(parsed.query)["loginCode"]
    assert parsed.path == "/oauth/authorize" and any(
        item["public"] == code for item in server.attempts.values()
    )
    x0, y0 = bounds[0].min(axis=0).round().astype(int)
    x1, y1 = bounds[0].max(axis=0).round().astype(int)
    interior = pixels[y0+2:y1-2, x0+2:x1-2]
    intermediate = np.count_nonzero((interior > 2) & (interior < 253))
    print(f"Decoded native {x1-x0}×{y1-y0} QR at {scale}×; intermediate pixels: {intermediate}", flush=True)
    assert intermediate <= 2, "the QR modules must have crisp black and white edges"
    with urlopen(url, timeout=5) as response:
        assert response.status == 200

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--scale", type=int, choices=(1, 2), default=2)
    parser.add_argument("--login", choices=("qr", "password"), default="qr")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="The native GTK test command after --")
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("supply the native GTK test command")
    work = Path(tempfile.mkdtemp(prefix="native-cloud-", dir=args.work.resolve()))
    print(f"Native test previews: {work}", flush=True)
    server = start_fixture()
    env = dict(os.environ, BOARD_WORK=str(work), OLA_TEST_PREVIEWS=str(work),
               OLA_TEST_NATIVE_CLOUD="1", GDK_SCALE=str(args.scale),
               GSETTINGS_BACKEND="memory", PANGOCAIRO_BACKEND="fc",
               OLA_WHITEBOARD_TEST_ORIGIN=f"http://127.0.0.1:{server.server_port}")
    if args.scale == 1:
        env["GDK_WIN32_DISABLE_HIDPI"] = "1"
    else:
        env.pop("GDK_WIN32_DISABLE_HIDPI", None)
    if args.login == "password":
        env["OLA_TEST_NATIVE_PASSWORD"] = "1"
    # Keep all test settings, drafts and cache data in the disposable directory.
    env.update({key: str(work) for key in ("LOCALAPPDATA", "APPDATA", "XDG_CACHE_HOME",
                                          "XDG_CONFIG_HOME", "XDG_DATA_HOME")})
    process = subprocess.Popen(command, env=env, cwd=REPO)
    try:
        if args.login == "qr":
            preview = work / "mock-classroom-qr.png"
            deadline = time.monotonic() + 110
            while not preview.is_file() or preview.stat().st_size == 0:
                assert process.poll() is None, "native GTK test exited before showing the login"
                assert time.monotonic() < deadline, "native GTK test did not show a QR preview"
                time.sleep(.05)
            approve_from_preview(server, preview, args.scale)
        assert process.wait(timeout=110) == 0, "native GTK test failed"
        boards = [node for node in server.whiteboard_nodes if node["nodeType"] == "file"]
        assert len({node["id"] for node in boards}) == 4
        assert {node["name"]: node["parentId"] for node in boards} == {
            "云盘三角形.rnote": "",
            "菜单另存测试.olabn": WHITEBOARDS,
            "当前目录另存测试.olabn": FOLDER,
            "默认目录另存测试.olabn": WHITEBOARDS,
        }
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=8)
        server.shutdown()
        server.server_close()

if __name__ == "__main__":
    main()
