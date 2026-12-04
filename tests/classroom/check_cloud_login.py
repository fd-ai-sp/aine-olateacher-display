"""Exercise the Windows board through WebView2 against a disposable cloud account service."""
import argparse
import base64
import gzip
import hashlib
import json
import os
import secrets
import socket
import subprocess
import tempfile
import threading
import time
import urllib.request
from email.parser import BytesParser
from email.policy import default as mail_policy
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

from playwright.sync_api import expect, sync_playwright

TENANT = "1900000000000000009"
USERS = {"chen": ("1900000000000000001", "陈老师"), "li": ("1900000000000000002", "李老师")}
FOLDER = "1900000000000000011"
FILE = "1900000000000000012"
IMAGE = "1900000000000000013"
WHITEBOARDS = "1900000000000000014"
from io import BytesIO
from PIL import Image

picture = BytesIO()
Image.new("RGB", (32, 20), (37, 91, 71)).save(picture, format="PNG")
PNG = picture.getvalue()
RESOURCE = "/api/v1/cloud/resource/api/v1"

class Cloud(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def check_board_snapshot(self, snapshot):
        scene, _assets = snapshot["olaClassroomV1"]
        assert len(scene["pages"]) == 2 and scene["pages"][0]["lesson"]
        assert scene["pages"][0]["items"], "visible teacher ink must be included in the copy"

    def reply(self, value, code=200):
        data = value if isinstance(value,bytes) else json.dumps(value,ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("Content-Type","application/octet-stream" if isinstance(value,bytes) else "application/json")
        self.send_header("Content-Length",str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.path.startswith(RESOURCE + "/"):
            if self.headers.get("Authorization") != "Bearer fixture-chen":
                return self.reply({}, 401)
            if self.path == RESOURCE + "/uploads":
                message = BytesParser(policy=mail_policy).parsebytes(
                    b"Content-Type: " + self.headers["Content-Type"].encode() + b"\r\n\r\n" + raw)
                part, = message.iter_parts()
                assert part.get_param("name", header="content-disposition") == "file"
                if part.get_filename().endswith(".rnote"):
                    if self.server.fail_next_whiteboard:
                        self.server.fail_next_whiteboard = False
                        return self.reply({}, 500)
                    data = part.get_payload(decode=True)
                    saved = json.loads(gzip.decompress(data))
                    self.check_board_snapshot(saved["data"]["engine_snapshot"])
                    id = str(1900000000000000015 + len(self.server.whiteboard_files))
                    url = "/api/resource/uploads/files/whiteboards/" + id + ".rnote"
                    self.server.whiteboard_files[url] = (id, data)
                    return self.reply({"code":200, "data":{"url":url}})
                self.server.pc_bytes = part.get_payload(decode=True)
                return self.reply({"code":200, "data":{"url":"/api/resource/uploads/files/202612/"+IMAGE+".png"}})
            if self.path == RESOURCE + "/cloud-drive/nodes":
                node = json.loads(raw)
                if node["fileUrl"] in self.server.whiteboard_files:
                    id, data = self.server.whiteboard_files[node["fileUrl"]]
                    if node["useDefaultWhiteboardFolder"]:
                        assert node["parentId"] == ""
                        node["parentId"] = WHITEBOARDS
                    record = {**node, "id":id, "ownerId":USERS["chen"][0], "tenantId":TENANT,
                              "fileSize":len(data), "mimeType":"application/octet-stream"}
                    self.server.whiteboard_nodes.append(record)
                    return self.reply({"code":200, "data":record})
                assert node["parentId"] == FOLDER and node["fileSize"] == len(self.server.pc_bytes)
                self.server.pc_image = {**node,"id":IMAGE,"ownerId":USERS["chen"][0],"tenantId":TENANT,"updatedAt":"2026-12-03T09:00:00Z"}
                return self.reply({"code":200,"data":self.server.pc_image})
            if self.path == RESOURCE + "/cloud-drive/downloads":
                ids = json.loads(raw)["nodeIds"]
                return self.reply({"code":200, "data":[
                    {"id": n["id"], "name": n["name"], "url": n["fileUrl"], "mimeType": n["mimeType"]}
                    for n in self.server.whiteboard_nodes if n["id"] in ids
                ]})
            return self.reply({}, 404)
        body=json.loads(raw or b"{}")
        attempts=self.server.attempts
        route=self.path.removeprefix("/api/coordination/v1/login/")
        if route=="start":
            public=secrets.token_urlsafe(24); device=secrets.token_urlsafe(32)
            attempts[device]={"public":public,"challenge":body["codeChallenge"],"user":None}
            self.reply({"device_code":device,"user_code":public,"expires_in":300,"interval":1})
        elif route=="browser/discover":
            candidates = [{"loginDomainId":"cloud","tenantId":TENANT,"platformName":"测试学校"}]
            if body["username"] == "li":
                candidates.insert(0, {"loginDomainId":"other","tenantId":"1900000000000000008","platformName":"另一所学校"})
            self.reply({"complete":True,"candidates":candidates})
        elif route=="browser/authorize":
            attempt=next(v for v in attempts.values() if v["public"]==body["loginCode"])
            if body["username"] not in USERS or body["password"]!="fixture-only" or body["tenantId"]!=TENANT: return self.reply({},403)
            attempt["user"]=body["username"]; self.reply({"status":"approved"})
        elif route in ("poll","exchange"):
            a=attempts[body["deviceCode"]]
            if not a["user"] or route=="poll":return self.reply({"status":"approved" if a["user"] else "pending"})
            actual=base64.urlsafe_b64encode(hashlib.sha256(body["codeVerifier"].encode()).digest()).decode().rstrip("=")
            if actual!=a["challenge"]:return self.reply({},403)
            user=a["user"];self.reply({"access_token":"fixture-"+user,"expires_in":3600,"tenant_id":TENANT,"user_id":USERS[user][0],"real_name":USERS[user][1],"account":user})
        elif self.path.endswith("/logout"):
            self.reply({"success":True})
        else:self.reply({},404)

    def do_GET(self):
        path=urlsplit(self.path)
        if path.path=="/oauth/authorize":
            public=parse_qs(path.query)["loginCode"][0]
            a=next(v for v in self.server.attempts.values() if v["public"]==public)
            a["user"]="chen";return self.reply({"status":"approved"})
        account=self.headers.get("Authorization","").removeprefix("Bearer fixture-")
        if account not in USERS:return self.reply({},401)
        owner,name=USERS[account]
        def node(id,title,kind="file",mime="text/plain",size=0):
            return {"id":id,"ownerId":owner,"tenantId":TENANT,"name":title,"nodeType":kind,"mimeType":mime,"fileSize":size,"updatedAt":"2026-12-03T09:00:00Z"}
        doc=node(FILE,name+"的学习单","doc");doc["docType"]="richtext";doc["content"]="<p>"+name+"的备课正文</p>"
        img=node(IMAGE,"课堂题图.png","file","image/png",len(PNG));img["fileUrl"]="/api/resource/uploads/files/202612/"+IMAGE+".png"
        if self.server.pc_image is not None:
            img = self.server.pc_image if account == "chen" else None
        if path.path==RESOURCE+"/cloud-drive/nodes":
            parent = parse_qs(path.query).get("parentId", [""])[0]
            items = ([doc, img] if img else [doc]) if parent == FOLDER else []
            if parent == "":
                items.append(node(FOLDER, "备课资料", "folder"))
                if account == "chen" and any(n["parentId"] == WHITEBOARDS for n in self.server.whiteboard_nodes):
                    items.append(node(WHITEBOARDS, "我的白板", "folder"))
            if account == "chen":
                items.extend(n for n in self.server.whiteboard_nodes if n["parentId"] == parent)
            self.reply({"success":True,"data":items})
        elif path.path==RESOURCE+"/cloud-drive/nodes/"+FILE:self.reply({"success":True,"data":doc})
        elif img and path.path==RESOURCE+"/cloud-drive/nodes/"+IMAGE:self.reply({"success":True,"data":img})
        elif img and path.path.endswith("/"+IMAGE+".png"): self.reply(self.server.pc_bytes if self.server.pc_image else PNG)
        elif account == "chen" and path.path.startswith(RESOURCE+"/uploads/files/whiteboards/"):
            url = path.path.replace(RESOURCE+"/uploads", "/api/resource/uploads", 1)
            self.reply(self.server.whiteboard_files[url][1])
        elif account == "chen" and (whiteboard := next(
            (n for n in self.server.whiteboard_nodes if path.path == RESOURCE+"/cloud-drive/nodes/"+n["id"]), None
        )):
            self.reply({"success":True, "data":whiteboard})
        else:self.reply({},404)

def decode_qr(page):
    import cv2
    import numpy as np
    pixels = cv2.imdecode(np.frombuffer(page.locator(".qr-tile").screenshot(timeout=50000), np.uint8), cv2.IMREAD_GRAYSCALE)
    return cv2.QRCodeDetector().detectAndDecode(cv2.resize(pixels, None, fx=3, fy=3, interpolation=cv2.INTER_NEAREST))[0]


def check_official_login(page):
    import re
    page.get_by_role("button", name="课堂连接", exact=True).click()
    expect(page.get_by_role("heading", name="课堂连接")).to_be_visible()
    expect(page.get_by_text("用欧拉老师移动端扫码")).to_be_visible(timeout=50000)
    url = decode_qr(page)
    assert re.fullmatch(r"https://olateacher\.amdox\.com\.cn/oauth/authorize\?loginCode=[A-Za-z0-9_-]{16,768}", url)
    with urllib.request.urlopen(url, timeout=15) as response:
        assert response.status == 200 and "html" in response.headers.get_content_type()
    page.get_by_role("button", name="用户名登录", exact=True).click()
    expect(page.get_by_label("用户名", exact=True)).to_be_visible()
    expect(page.get_by_label("密码", exact=True)).to_be_visible()
    page.locator("#modal-close").click()
    page.locator("#library").click()
    expect(page.get_by_role("button", name="去登录")).to_be_visible()
    assert page.locator("#drawer select,#source-toggle").count() == 0


def save_button(page):
    return page.get_by_role("button", name="另存到云盘", exact=True)


def save_whiteboard(page, name, folder=None, retry=False):
    page.get_by_role("button", name="板书文件", exact=True).click()
    expect(save_button(page)).to_be_enabled()
    save_button(page).click()
    dialog = page.get_by_role("dialog", name="另存到云盘")
    dialog.get_by_label("文件名").fill(name)
    expect(dialog.get_by_text("我的云盘 / 我的白板", exact=True)).to_be_visible()
    if folder:
        dialog.get_by_role("button", name="选择位置", exact=True).click()
        dialog.get_by_role("button", name=folder, exact=True).click()
        expect(dialog.get_by_text(f"我的云盘 / {folder}", exact=True)).to_be_visible()
        dialog.get_by_role("button", name="选择此位置", exact=True).click()
    save = dialog.get_by_role("button", name="保存", exact=True)
    save.click()
    if retry:
        expect(dialog.get_by_role("alert")).to_contain_text("云端请求失败")
        expect(save).to_be_enabled()
        save.click()
    expect(dialog).to_be_hidden(timeout=15000)


def check(page, origin, shots, server):
    expect(page.get_by_role("button",name="课堂连接",exact=True)).to_be_visible()
    page.get_by_role("button", name="板书文件", exact=True).click()
    expect(save_button(page)).to_be_disabled(timeout=3000)
    expect(page.get_by_role("button", name="保存板书", exact=True)).to_be_enabled()
    page.locator("#modal-close").click()
    page.mouse.move(360, 480)
    page.mouse.down()
    page.mouse.move(470, 510, steps=6)
    page.mouse.up()
    expect(page.locator("#undo")).to_be_enabled()
    page.locator("#pair").click()
    expect(page.get_by_role("heading",name="课堂连接")).to_be_visible()
    expect(page.get_by_role("button",name="用户名登录",exact=True)).to_be_visible(timeout=3500)
    expect(page.get_by_role("button",name="扫码登录",exact=True)).to_be_visible()
    expect(page.locator(".qr-tile")).to_be_visible()
    assert not any(s in page.locator("#modal").inner_text() for s in ["局域网","配对","证书指纹","IP 地址"])
    url = decode_qr(page)
    assert url.startswith(origin+"/oauth/authorize?loginCode=")
    if shots:page.screenshot(path=shots/"classroom-connect-1600.png")
    with urllib.request.urlopen(url,timeout=5) as response: assert response.status==200
    expect(page.locator("#drawer")).to_be_visible(timeout=12000)
    assert page.locator("#drawer select,#source-toggle,#source-options").count()==0
    server.fail_next_whiteboard = True
    save_whiteboard(page, "默认位置板书", retry=True)
    page.get_by_role("button", name="我的白板", exact=True).click()
    expect(page.locator("#file-list")).to_contain_text("默认位置板书.rnote")
    page.locator("#cloud-up").click()
    save_whiteboard(page, "再次保存板书")
    expect(page.get_by_role("button", name="我的白板", exact=True)).to_have_count(1)
    save_whiteboard(page, "指定位置板书", folder="备课资料")
    page.get_by_role("button",name="备课资料",exact=True).click()
    expect(page.locator("#file-list")).to_contain_text("陈老师的学习单")
    expect(page.locator("#file-list")).to_contain_text("指定位置板书.rnote")
    if shots:page.screenshot(path=shots/"classroom-cloud-drive.png")
    page.locator("#file-list article").filter(has_text="陈老师的学习单").get_by_role("button",name="打开").click()
    expect(page.frame_locator("#modal iframe[sandbox]").locator("p")).to_have_text("陈老师的备课正文",timeout=4000)
    page.locator("#modal-close").click()
    pictures = page.locator("#world image")
    original_count = pictures.count()
    page.locator("#file-list article").filter(has_text="课堂题图.png").get_by_role("button",name="插入白板").click()
    expect(pictures).to_have_count(original_count+1)
    page.locator("#undo").click()
    expect(pictures).to_have_count(original_count)
    page.locator("#pair").click()
    expect(page.locator("#modal")).to_contain_text("陈老师")
    page.get_by_role("button",name="退出登录",exact=True).click()
    expect(page.get_by_role("button",name="用户名登录",exact=True)).to_be_visible()
    page.locator("#modal-close").click()
    page.get_by_role("button", name="板书文件", exact=True).click()
    expect(save_button(page)).to_be_disabled()
    page.locator("#modal-close").click()
    page.locator("#pair").click()
    page.get_by_role("button",name="用户名登录",exact=True).click()
    page.get_by_label("用户名",exact=True).fill("li")
    page.get_by_label("密码",exact=True).fill("wrong")
    page.get_by_role("button",name="登录",exact=True).click()
    page.get_by_role("combobox",name="所属平台",exact=True).select_option(label="测试学校")
    page.get_by_role("button",name="登录",exact=True).click()
    expect(page.locator("#modal [role=alert]")).to_contain_text("密码")
    page.get_by_label("密码",exact=True).fill("fixture-only")
    if shots:page.screenshot(path=shots/"classroom-username.png")
    page.get_by_role("button",name="登录",exact=True).click()
    expect(page.locator("#modal")).to_be_hidden(timeout=12000)
    expect(page.get_by_role("button", name="我的白板", exact=True)).to_have_count(0)
    page.get_by_role("button",name="备课资料",exact=True).click()
    expect(page.locator("#file-list")).to_contain_text("李老师的学习单")
    expect(page.locator("#file-list")).not_to_contain_text("陈老师")
    expect(page.locator("#file-list")).not_to_contain_text("指定位置板书.rnote")
    expect(page.locator("#drawer")).not_to_contain_text("李老师的备课正文")
    page.locator("#pair").click()
    expect(page.locator("#modal")).to_contain_text("李老师")
    expect(page.locator("#modal")).to_contain_text("测试学校")
    if shots:page.screenshot(path=shots/"classroom-account.png")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe",type=Path,required=True)
    parser.add_argument("--work",type=Path,required=True)
    parser.add_argument("--screenshots",type=Path)
    parser.add_argument("--production-smoke",action="store_true",help="Verify the packaged binary issues an official QR and opens its live authorization page")
    parser.add_argument("--pc-root",type=Path,help="Upload the fixture with the teacher PC’s actual cloud handlers before starting the board")
    args=parser.parse_args()
    server=ThreadingHTTPServer(("127.0.0.1",0),Cloud);server.attempts={};server.pc_image=None;server.pc_bytes=None
    server.whiteboard_files = {}
    server.whiteboard_nodes = []
    server.fail_next_whiteboard = False
    threading.Thread(target=server.serve_forever,daemon=True).start()
    origin="http://127.0.0.1:"+str(server.server_port)
    if args.pc_root:
        subprocess.run(["node", "--experimental-strip-types", str(Path(__file__).with_name("upload_drive_fixture.mjs")),
                        args.pc_root.resolve().as_uri() + "/", origin, FOLDER, base64.b64encode(PNG).decode()], check=True, timeout=20)
        assert server.pc_image["name"] == "课堂题图.png" and server.pc_bytes == PNG
    with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
    work=Path(tempfile.mkdtemp(dir=args.work));endpoint=f"http://127.0.0.1:{port}"
    env=dict(os.environ,OLA_WHITEBOARD_TEST_ORIGIN=origin,XDG_DATA_HOME=str(work/"data"),XDG_CONFIG_HOME=str(work/"config"),XDG_CACHE_HOME=str(work/"cache"),WEBVIEW2_USER_DATA_FOLDER=str(work/"webview"),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-address=127.0.0.1 --remote-debugging-port={port} --force-device-scale-factor=1")
    proc=subprocess.Popen([str(args.exe.resolve())],env=env,cwd=args.exe.resolve().parent,creationflags=subprocess.CREATE_NO_WINDOW,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        for _ in range(110):
            assert proc.poll() is None,"白板进程提前结束"
            try:
                with urllib.request.urlopen(endpoint+"/json/list",timeout=.4) as res:
                    if any(t["url"]=="http://classroom.localhost/index.html" for t in json.load(res)):break
            except OSError:pass
            time.sleep(.25)
        with sync_playwright() as pw:
            browser=pw.chromium.connect_over_cdp(endpoint)
            page=next(p for c in browser.contexts for p in c.pages if p.url=="http://classroom.localhost/index.html")
            page.set_viewport_size({"width":1600,"height":900})
            if args.production_smoke:
                check_official_login(page)
                print("Packaged WebView2 issued an official QR, the live authorization page opened, and both login choices passed.")
            else:
                check(page,origin,args.screenshots,server)
                if args.pc_root:
                    saved = server.whiteboard_nodes[0]
                    _, data = server.whiteboard_files[saved["fileUrl"]]
                    subprocess.run([
                        "node", "--experimental-strip-types", str(Path(__file__).with_name("upload_drive_fixture.mjs")),
                        args.pc_root.resolve().as_uri() + "/", origin, saved["id"],
                        hashlib.sha256(data).hexdigest(), "download",
                    ], check=True, timeout=20)
                print("Login gating, editable cloud copies, default and chosen folders, retry and account isolation passed.")
    finally:
        proc.terminate();proc.wait(timeout=10);server.shutdown();server.server_close()

if __name__=="__main__":main()
