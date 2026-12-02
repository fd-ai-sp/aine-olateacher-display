"""Exercise the component library in a running WebView2 classroom with a disposable board."""
import argparse
from playwright.sync_api import expect, sync_playwright


def screen(page, point):
    return page.evaluate("""([x,y]) => {
        const p = new DOMPoint(x,y).matrixTransform(document.querySelector('#world').getScreenCTM());
        return [p.x,p.y];
    }""", point)


def drag(page, start, end):
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(*end, steps=5)
    page.mouse.up()


def items(page):
    return page.evaluate("JSON.parse(snapshot()).pages[model.page].items")


def check_dragging(page):
    catalog = page.locator("#component-library")
    ghost = page.locator("#gesture > *")
    target = screen(page, [520, 250])
    session = page.context.new_cdp_session(page)
    for pointer in ("mouse", "pen", "touch"):
        catalog.click()
        card = page.locator('[data-preset="circle"]').bounding_box()
        x, y = card["x"] + card["width"] / 2, card["y"] + card["height"] / 2
        if pointer == "touch":
            session.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
            def touch(kind, points):
                session.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})
            touch("touchStart", [{"x": x, "y": y}])
            touch("touchMove", [{"x": x - 30, "y": y}])
            touch("touchMove", [{"x": target[0], "y": target[1]}])
        else:
            def move(kind, at, buttons):
                session.send("Input.dispatchMouseEvent", {
                    "type": kind, "x": at[0], "y": at[1], "buttons": buttons,
                    "button": "left" if kind != "mouseMoved" else "none", "pointerType": pointer,
                    "clickCount": int(kind != "mouseMoved"),
                })
            move("mouseMoved", [x, y], 0)
            move("mousePressed", [x, y], 1)
            move("mouseMoved", [x - 30, y], 1)
            move("mouseMoved", target, 1)
        expect(ghost).to_have_count(1, timeout=1800)
        assert items(page) == [], "preview must not save a stroke"
        if pointer == "touch":
            touch("touchEnd", [])
            session.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
        else:
            move("mouseReleased", target, 0)
        expect(page.locator("#objects ellipse")).to_have_count(1)
        center = items(page)[0]["pts"][0]
        assert abs(center["x"] - 520) < 2 and abs(center["y"] - 250) < 2, (pointer, center)
        page.locator("#undo").click()
        assert items(page) == [], pointer

    catalog.click()
    card = page.locator('[data-component="grid"]')
    card.click()
    page.mouse.move(*target)
    expect(ghost).to_have_count(1)
    first = ghost.get_attribute("d")
    page.mouse.move(target[0] + 56, target[1] + 14)
    assert ghost.get_attribute("d") != first, "click-to-place preview should follow the pointer"
    page.keyboard.press("Escape")
    expect(ghost).to_have_count(0)

    catalog.click()
    card = page.locator('[data-component="grid"]').bounding_box()
    start = (card["x"] + card["width"] / 2, card["y"] + card["height"] / 2)
    drag(page, start, (300, 32))
    assert items(page) == [], "dropping over the title bar must cancel"
    expect(page.locator("#placement")).to_be_hidden()
    expect(page.locator("#catalog")).to_be_visible()
    page.locator("#catalog-close").click()
    session.detach()
    print("Mouse, pen and touch drag/drop, following preview and outside cancellation passed")


def exercise(page):
    page.set_viewport_size({"width": 1600, "height": 900})
    page.locator("#add-page").click()
    assert items(page) == []
    check_dragging(page)
    catalog = page.locator("#component-library")
    catalog.click()
    search = page.get_by_role("searchbox")
    search.fill("quadratic")
    assert page.locator("[data-component]").all_text_contents() == ["二次贝塞尔"]
    search.fill("无匹配")
    assert page.locator(".component-empty").is_visible()
    search.fill("")
    for group, count in [("basic", 6), ("curves", 3), ("axes", 4), ("plane", 49), ("solid", 21), ("all", 78)]:
        page.locator(f'[data-group="{group}"]').click()
        expect(page.locator("[data-component]")).to_have_count(count)
    cards = page.locator("[data-component]").evaluate_all("buttons => buttons.map(b => b.dataset.component)")
    assert len(cards) == len(set(cards)) == 78
    assert {"cube", "sphere", "hexagonal_frustum", "sector", "hyperbola", "isosceles_right_triangle"} <= set(cards)
    page.locator("#library").click()
    assert page.locator("#catalog").is_hidden() and page.locator("#drawer").is_visible()
    page.locator("#drawer-close").click()

    for i, key in enumerate(cards):
        catalog.click()
        card = page.locator(f'[data-component="{key}"]')
        card.scroll_into_view_if_needed()
        rect = card.bounding_box()
        x, y = rect["x"] + rect["width"]/2, rect["y"] + rect["height"]/2
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x - 35, y, steps=3)
        page.mouse.move(460 + (i % 3) * 65, 330 + (i % 4) * 35, steps=4)
        expect(page.locator("#gesture > *")).to_have_count(1)
        page.mouse.up()
        assert page.locator("#catalog").is_hidden()
        assert page.locator("#placement").is_hidden()
        placed = items(page)
        assert len(placed) == i + 1, key
        hit = page.locator("#selected [data-handle]").first
        center = hit.bounding_box()
        start = (center["x"] + center["width"] / 2, center["y"] + center["height"] / 2)
        drag(page, start, (start[0] + 14, start[1] + 13))
        edited = items(page)
        assert edited[-1]["pts"] != placed[-1]["pts"], key
        page.locator("#undo").click()
        assert items(page) == placed, key
        page.locator("#undo").click()
        assert len(items(page)) == i, key
        page.locator("#redo").click()
        page.locator("#redo").click()
        assert items(page) == edited, key

    for cancel in ("button", "escape", "tool", "page"):
        catalog.click()
        page.locator('[data-component="arrow"]').click()
        if cancel == "button":
            page.locator("#placement-cancel").click()
        elif cancel == "escape":
            page.keyboard.press("Escape")
        elif cancel == "tool":
            page.locator('button[data-tool="pen"]').click()
        else:
            page.locator("#prev").click()
            page.locator("#next").click()
        assert page.locator("#placement").is_hidden()
        assert len(items(page)) == len(cards)

    before = items(page)
    page.locator("#doc-menu").click()
    page.get_by_role("button", name="保存板书", exact=True).click()
    expect(page.locator("#notice")).to_have_text("已保存随堂板书.rnote", timeout=12000)
    page.reload()
    expect(page.locator("#objects > *")).to_have_count(len(cards))
    # Native serialization can round floating-point coordinates below display precision.
    def normalized(points):
        return [[round(p["x"], 8), round(p["y"], 8)] for p in points]
    after = items(page)
    for a, b in zip(after, before, strict=True):
        assert a["id"] == b["id"] and a["kind"] == b["kind"] and normalized(a["pts"]) == normalized(b["pts"])
    print(f"{len(cards)} direct card drags, handle edits, undo/redo, four cancel paths and native reopen passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    args = parser.parse_args()
    with sync_playwright() as api:
        browser = api.chromium.connect_over_cdp(args.cdp)
        board = next(p for ctx in browser.contexts for p in ctx.pages if p.url == "http://classroom.localhost/index.html")
        exercise(board)
