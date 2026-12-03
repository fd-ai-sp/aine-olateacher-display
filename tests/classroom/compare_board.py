"""Compare a running Windows sample and the approved, independent design on its WebView2 renderer.

Use an isolated, signed-out classroom profile with the default lesson and no saved board.
The approved PNGs independently anchor the 1600 x 900 comparison. Other sizes use the responsive HTML.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw
from playwright.sync_api import expect, sync_playwright


def capture(page, width, height, destination, label):
    page.set_viewport_size({"width": width, "height": height})
    page.reload(wait_until="load")
    expect(page.locator(".pill-count")).to_have_text("0" if label == "actual" else "3")
    page.evaluate("document.fonts.ready")
    page.locator('button[data-tool="pen"]').click()
    page.locator("#component-library").click()
    page.locator("#catalog").wait_for()
    assert page.locator("[data-component]").count() == (78 if label == "actual" else 13)
    if label == "actual":
        tabs = page.locator(".catalog-groups button")
        assert tabs.count() == 6
        assert all(b["height"] >= 48 for b in tabs.evaluate_all("buttons=>buttons.map(b=>b.getBoundingClientRect().toJSON())"))
    assert page.locator("[data-preset]").count() == 3
    assert page.locator("#drawer").is_hidden()
    page.mouse.move(0, 0)
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    if label == "design":
        # Anchor the independently published screen before reserving the scrollbar
        # that the expanded catalog needs at every height.
        page.screenshot(path=destination / f"original-components-{width}.png")
        page.locator("#catalog-list").evaluate("el=>el.style.overflowY='scroll'")
        page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-components-{width}.png")
    # The signed-off v1 predates the two category tabs, the corrected line label and
    # the appended school sections. Compare every other pixel against the original.
    changed = page.evaluate("""() => {
        const clip=document.querySelector('#catalog-list').getBoundingClientRect(), panel=document.querySelector('#catalog').getBoundingClientRect();
        const rect=e=>e.getBoundingClientRect();
        const boxes=[rect(document.querySelector('.catalog-groups')), rect(document.querySelector('[data-component=line] span'))];
        for (const el of document.querySelectorAll('.catalog-section.plane, .catalog-section.solid')) {
            const b=rect(el);
            if(b.top < clip.bottom) boxes.push({left:clip.left,right:clip.right,top:Math.max(clip.top,b.top),bottom:clip.bottom});
        }
        boxes.push({left:clip.right-9,right:panel.right,top:clip.top,bottom:clip.bottom});
        return boxes.map(b=>[Math.floor(b.left)-1,Math.floor(b.top)-1,Math.ceil(b.right)+1,Math.ceil(b.bottom)+1]);
    }""")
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
    expect(page.locator("#selected [data-handle]")).to_have_count(4)
    page.locator("#notice").wait_for(state="hidden")
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-main-{width}.png")
    page.locator("#undo").click()
    page.locator("#redo").click()
    page.locator("#library").click()
    page.locator("#drawer").wait_for()
    if label == "actual":
        assert abs(page.locator("#drawer").bounding_box()["width"] - max(354, min(426, width * .253))) <= 1
        expect(page.locator("#drawer")).to_contain_text("我的云盘")
        expect(page.locator("#drawer").get_by_role("button", name="去登录")).to_be_visible()
        expect(page.locator("#drawer select, #source-toggle")).to_have_count(0)
    else:
        assert page.locator(".item").count() == 3
        assert page.locator("#drawer").bounding_box()["width"] == 354
    assert page.locator(".dock").bounding_box()["height"] == 72
    assert page.evaluate("document.documentElement.scrollWidth===innerWidth")
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.mouse.move(0, 0)
    page.evaluate("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
    page.screenshot(path=destination / f"{label}-inbox-{width}.png")
    account_indicators = page.evaluate("""() => ['.pill-count', '.lamp'].map(selector => {
        const b=document.querySelector(selector).getBoundingClientRect();
        return [Math.floor(b.left)-1,Math.floor(b.top)-1,Math.ceil(b.right)+1,Math.ceil(b.bottom)+1];
    })""")
    return changed, account_indicators


def differences(actual, expected, changed=(), channel_tolerance=0):
    with Image.open(actual) as a, Image.open(expected) as b:
        assert a.size == b.size
        diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
        for rect in changed:
            ImageDraw.Draw(diff).rectangle(rect, fill=(0, 0, 0))
        histogram = diff.getcolors(diff.width * diff.height) or []
        return sum(n for n, color in histogram if max(color) > channel_tolerance)


def compare_pixels(actual, expected, regions, hardware):
    count = differences(actual, expected, regions)
    # Windows GPU compositing can round antialiased edges by one RGB level even
    # between two captures of the same path. The software-rendered pass stays exact.
    if hardware and 0 < count <= 32 and differences(actual, expected, regions, channel_tolerance=1) == 0:
        print(f"  {count} hardware edge pixels differed by one channel level")
        return 0
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--raster", choices=["windows", "software"], default="windows",
                        help="Compare archived PNGs on their Windows GPU renderer. Compare live views exactly on software.")
    parser.add_argument("--cdp", required=True)
    parser.add_argument("--design", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    html = (args.design / "whiteboard-v1-prototype.html").read_text(encoding="utf-8")
    sizes = [(1600, 900), (1280, 720), (1920, 1080)]
    changed, account_indicators = {}, {}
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
                changed[width], account_indicators[width] = capture(page, width, height, args.output, "actual")
                page.route(url, serve_design)
                try:
                    catalog, indicators = capture(page, width, height, args.output, "design")
                    changed[width] += catalog
                    account_indicators[width] += indicators
                finally:
                    page.unroute(url, serve_design)
        finally:
            page.reload(wait_until="load")
    errors = []
    for width, height in sizes:
        # The updated drawer has its own signed-off drawing and behavioral/layout checks above.
        for view in ["main", "components"]:
            actual = args.output / f"actual-{view}-{width}.png"
            expected = args.output / f"design-{view}-{width}.png"
            regions = account_indicators[width] + (changed[width] if view == "components" else [])
            count = compare_pixels(actual, expected, regions, args.raster == "windows")
            print(f"{width}x{height} {view}: {count} different RGB pixels")
            if count:
                errors.append((width, view, count))
            if width == 1600 and args.raster == "windows":
                reference = args.output / f"original-components-{width}.png" if view == "components" else actual
                regions = account_indicators[width] if view == "main" else ()
                anchor = compare_pixels(reference, args.design / f"whiteboard-v1-{view}.png", regions, True)
                print(f"  approved PNG: {anchor} different pixels")
                if anchor:
                    errors.append((width, view, anchor))
    if errors:
        raise SystemExit(f"Visual regression: {errors}")


if __name__ == "__main__":
    main()
