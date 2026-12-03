"""Check source isolation and selection after reload against a disposable native board.

Run with --cdp http://127.0.0.1:<WebView2 debug port>. Writes three tiny test receipts.
"""
import argparse
import concurrent.futures
import hashlib
import http.client
import json
import re
import secrets
import ssl
import uuid

from playwright.sync_api import expect, sync_playwright


class PairedPC:
    def __init__(self, screen, teacher):
        self.address = screen["addresses"][0]
        self.pin = screen["fingerprint"]
        self.teacher = teacher
        self.token = None

    def request(self, method, endpoint, data=None):
        # Probe the real peer certificate before transmitting any pairing material.
        host, port = self.address.split(":")
        conn = http.client.HTTPSConnection(host, int(port), timeout=65, context=ssl._create_unverified_context())
        try:
            conn.connect()
            assert hashlib.sha256(conn.sock.getpeercert(True)).hexdigest() == self.pin
            headers = {"Authorization": "Bearer " + self.token} if self.token else {}
            if isinstance(data, dict):
                data = json.dumps(data, ensure_ascii=False).encode()
                headers["Content-Type"] = "application/json"
            conn.request(method, "/lan/v1/" + endpoint, data, headers)
            response = conn.getresponse()
            value = json.loads(response.read())
            assert response.status == 200, (response.status, value.get("error"))
            return value
        finally:
            conn.close()

    def pair(self, short_code):
        result = self.request("POST", "pairings", {"code": short_code, "teacherName": self.teacher,
                                                  "deviceName": "备课电脑", "sourceKey": secrets.token_hex(32)})
        self.token = result["token"]

    def send(self, filename):
        data = b"%PDF-1.4\n" + self.teacher.encode() + b"\n%%EOF"
        receipt = self.request("POST", "transfers", {
            "requestId": filename.encode().hex(), "targetDeviceId": self.pin, "displayName": filename,
            "contentType": "application/pdf", "sizeBytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
        })
        saved = self.request("PUT", "transfers/" + receipt["transferId"] + "/content", data)
        assert saved["state"] == "saved"

    def disconnect(self):
        if self.token:
            self.request("DELETE", "presence")
            self.token = None


def check(page):
    screen = page.evaluate("native('connection')")
    tag = uuid.uuid4().hex[:5]
    teachers = [PairedPC(screen, name + tag) for name in ["甲老师", "乙老师"]]
    page.locator("#pair").click()
    try:
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            for pc in teachers:
                page.get_by_role("button", name="扫码连接").click()
                page.get_by_role("button", name="手动配对").click()
                page.get_by_role("button", name="获取配对码").click()
                code = page.locator(".pair-code")
                expect(code).to_have_text(re.compile(r"\d{3} \d{3}"))
                request = pool.submit(pc.pair, code.inner_text().replace(" ", ""))
                page.locator(".pair-request").filter(has_text=pc.teacher).get_by_role("button", name="允许配对").click()
                request.result(timeout=10)
            simultaneous = [pool.submit(pc.send, "共同题目.pdf") for pc in teachers]
            for transfer in simultaneous:
                transfer.result(timeout=10)
        teachers[0].send("第二份学习单.pdf")
        page.locator("#modal-close").click()
        page.locator("#library").click()
        for i in [1, 0]:
            page.locator("#source-toggle").click()
            page.locator(".source-row").filter(has_text=teachers[i].teacher).click()
            rows = page.locator("#file-list article")
            expect(rows).to_have_count(1 if i else 2)
            assert all(teachers[i].teacher in s for s in rows.locator("small").all_text_contents())
            title = rows.first.locator(".row-title").bounding_box()
            action = rows.first.get_by_role("button", name="打开").bounding_box()
            assert action["x"] >= title["x"] + title["width"]
            assert abs(action["y"] + action["height"] / 2 - title["y"] - title["height"] / 2) <= 2
        teachers[0].disconnect()
        page.reload(wait_until="load")
        page.locator("#library").click()
        expect(page.locator("#source-toggle")).to_contain_text(teachers[0].teacher)
        expect(page.locator("#file-list article")).to_have_count(2)
        page.locator("#source-toggle").click()
        selected = page.locator(".source-row").first
        expect(selected).to_have_attribute("aria-pressed", "true")
        expect(selected).to_contain_text("离线")
    finally:
        for pc in teachers:
            pc.disconnect()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.connect_over_cdp(args.cdp)
        page = next(p for ctx in browser.contexts for p in ctx.pages if p.url == "http://classroom.localhost/index.html")
        check(page)
    print("Independent PC sources, same-name receipts and remembered offline selection verified.")
