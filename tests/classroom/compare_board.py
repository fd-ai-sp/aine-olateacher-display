"""Compare a running Windows sample and the approved, independent design on its WebView2 renderer.

Use an isolated sample profile with the three design receipts, the default lesson and no saved board.
The approved PNGs independently anchor the 1600 x 900 comparison. Other sizes use the responsive HTML.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageChops
from playwright.sync_api import expect, sync_playwright


def capture(page, width, height, destination, label):
    page.set_viewport_size({"width": width, "height": height})
    page.reload(wait_until="load")
    page.wait_for_function("document.querySelector('.pill-count')?.textContent==='3'")
    page.evaluate("document.fonts.ready")
    page.locator("#component-library").click()
    page.locator("#catalog").wait_for()
    assert page.locator("[data-component]").count() == 13
    assert page.locator("[data-preset]").count() == 3
    assert page.locator("#drawer").is_hidden()
    page.mouse.move(0, 0)
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-components-{width}.png")
    page.locator("#catalog-close").click()
    page.locator('button[data-tool="geo"]').click()
    points = page.evaluate("""() => [[735,80],[1090,413]].map(([x,y])=>{
        const p=new DOMPoint(x,y).matrixTransform(document.querySelector('#world').getScreenCTM());
        return [p.x,p.y];
    })""")
    page.mouse.move(*points[0])
    page.mouse.down()
    page.mouse.move(*points[1], steps=9)
    page.mouse.up()
    page.wait_for_function("document.querySelectorAll('#selected [data-handle]').length===4")
    page.locator("#notice").wait_for(state="hidden")
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-main-{width}.png")
    page.locator("#undo").click()
    page.locator("#redo").click()
    page.locator("#library").click()
    page.locator("#drawer").wait_for()
    assert page.locator(".item").count() == 3
    assert page.locator("#drawer").bounding_box()["width"] == 354
    assert page.locator(".dock").bounding_box()["height"] == 72
    assert page.evaluate("document.documentElement.scrollWidth===innerWidth")
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.mouse.move(0, 0)
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-inbox-{width}.png")


def differences(actual, expected):
    with Image.open(actual) as a, Image.open(expected) as b:
        assert a.size == b.size
        diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
        histogram = diff.getcolors(diff.width * diff.height) or []
        return sum(n for n, color in histogram if color != (0, 0, 0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    parser.add_argument("--design", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    html = (args.design / "whiteboard-v1-prototype.html").read_text(encoding="utf-8")
    sizes = [(1600, 900), (1280, 720), (1920, 1080)]
    with sync_playwright() as api:
        browser = api.chromium.connect_over_cdp(args.cdp)
        page = next(p for ctx in browser.contexts for p in ctx.pages if p.url == "http://classroom.localhost/index.html")
        # The design PNGs show the window's normal-state control.
        if page.evaluate("native('windowState')"):
            page.locator("#full").click()
            expect(page.locator("#full")).to_have_attribute("aria-label", "最大化窗口")
        url = page.url
        def serve_design(route):
            route.fulfill(status=200, content_type="text/html; charset=utf-8", body=html)
        # Keep the same viewport, fonts and compositor for each production/design pair.
        try:
            for width, height in sizes:
                capture(page, width, height, args.output, "actual")
                page.route(url, serve_design)
                try:
                    capture(page, width, height, args.output, "design")
                finally:
                    page.unroute(url, serve_design)
        finally:
            page.reload(wait_until="load")
    errors = []
    for width, height in sizes:
        for view in ["main", "inbox", "components"]:
            actual = args.output / f"actual-{view}-{width}.png"
            expected = args.output / f"design-{view}-{width}.png"
            count = differences(actual, expected)
            print(f"{width}x{height} {view}: {count} different RGB pixels")
            if count:
                errors.append((width, view, count))
            if width == 1600:
                anchor = differences(actual, args.design / f"whiteboard-v1-{view}.png")
                print(f"  approved PNG: {anchor} different pixels")
                if anchor:
                    errors.append((width, view, anchor))
    if errors:
        raise SystemExit(f"Visual regression: {errors}")


if __name__ == "__main__":
    main()
