"""Check visible erase results in a running WebView2 classroom with a disposable board."""
import argparse

from playwright.sync_api import expect, sync_playwright

from check_components import screen


def ink_at(page, x, y, selector="#objects > *"):
    """Test the rendered outlines, including SVG transforms, in document coordinates."""
    return page.evaluate("""([x, y, selector]) => {
        const world = document.querySelector('#world');
        const screenPoint = new DOMPoint(x, y).matrixTransform(world.getScreenCTM());
        return [...document.querySelectorAll(selector)].some(node =>
            node instanceof SVGGeometryElement &&
            node.isPointInStroke(screenPoint.matrixTransform(node.getScreenCTM().inverse())));
    }""", [x, y, selector])


def draw_line(page, start, end, steps=1):
    page.mouse.move(*screen(page, start))
    page.mouse.down()
    page.mouse.move(*screen(page, end), steps=steps)
    page.mouse.up()


def check_default_lesson(page):
    title = page.get_by_text("三角形的内角和", exact=True)
    question = page.get_by_text("求 ∠C 的度数。", exact=True)
    result = page.get_by_text("= 60°", exact=True)
    eraser = page.locator('button[data-tool="eraser"]')
    expect(title).to_be_visible()
    box = title.bounding_box()
    eraser.click()
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    expect(title).to_be_hidden(timeout=1000)
    expect(question).to_be_visible()
    page.locator("#undo").click()
    expect(title).to_be_visible()
    page.locator("#redo").click()
    expect(title).to_be_hidden()

    assert ink_at(page, 280, 123, "#lesson path"), "the sample underline must be visible"
    draw_line(page, [280, 106], [280, 145])
    check_erased_lesson(page)
    page.locator("#undo").click()
    assert ink_at(page, 280, 123, "#lesson path")
    page.locator("#redo").click()
    check_erased_lesson(page)

    eraser.click()
    page.get_by_role("button", name="整对象擦", exact=True).click()
    box = result.bounding_box()
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    expect(result).to_be_hidden()
    assert ink_at(page, 207, 462, "#lesson path"), "whole-object erasing must keep the highlight beneath the result"
    page.locator("#undo").click()
    expect(result).to_be_visible()
    page.mouse.click(*screen(page, [263, 462]))
    assert not ink_at(page, 207, 462, "#lesson path"), "the highlight can be erased on its own"
    expect(result).to_be_visible()
    page.locator("#undo").click()
    eraser.click()
    page.get_by_role("button", name="分段擦", exact=True).click()


def check_erased_lesson(page):
    expect(page.get_by_text("三角形的内角和", exact=True)).to_be_hidden()
    expect(page.get_by_text("求 ∠C 的度数。", exact=True)).to_be_visible()
    assert not ink_at(page, 280, 123, "#lesson path"), "the sample underline must have a gap"
    assert all(ink_at(page, x, y, "#lesson path") for x, y in [(105, 125), (460, 127)])


def check_ink_click(page):
    page.locator("#add-page").click()
    page.locator('button[data-tool="pen"]').click()
    draw_line(page, [300, 240], [800, 240])
    assert all(ink_at(page, x, 240) for x in (360, 550, 740)), "line fixture must be visible"
    page.locator('button[data-tool="eraser"]').click()
    page.mouse.click(*screen(page, [550, 240]))
    assert ink_at(page, 360, 240) and ink_at(page, 740, 240), "erasing the middle must keep both ends"
    assert not ink_at(page, 550, 240), "there must be a gap at the pointer"


def check_circle_and_modes(page):
    page.locator("#add-page").click()
    page.locator("#component-library").click()
    page.locator('[data-preset="circle"]').click()
    page.mouse.click(*screen(page, [600, 250]))
    circle = page.locator("#objects ellipse")
    cx, cy, radius = circle.evaluate("e => [e.cx.baseVal.value, e.cy.baseVal.value, e.rx.baseVal.value]")
    page.locator('button[data-tool="eraser"]').click()
    page.mouse.click(*screen(page, [cx, cy]))
    assert circle.count() == 1, "touching the empty center must keep the original circle editable"
    page.mouse.click(*screen(page, [cx + radius, cy]))
    assert not ink_at(page, cx + radius, cy), "erase only the touched arc"
    assert ink_at(page, cx - radius, cy) and ink_at(page, cx, cy - radius), "keep the rest of the circle"
    page.locator("#undo").click()
    assert circle.count() == 1 and ink_at(page, cx + radius, cy), "one undo restores the geometric circle"
    page.locator("#redo").click()
    assert not ink_at(page, cx + radius, cy) and ink_at(page, cx - radius, cy)

    page.locator("#undo").click()
    eraser = page.locator('button[data-tool="eraser"]')
    eraser.click()
    local_mode = page.get_by_role("button", name="分段擦", exact=True)
    object_mode = page.get_by_role("button", name="整对象擦", exact=True)
    assert local_mode.is_visible() and local_mode.get_attribute("aria-pressed") == "true", "local erase is the default"
    trigger, popup = eraser.bounding_box(), page.locator("#eraser-options").bounding_box()
    assert abs(trigger["x"] + trigger["width"] / 2 - popup["x"] - popup["width"] / 2) < 4, "open above the eraser"
    assert 0 < trigger["y"] - popup["y"] - popup["height"] < 24
    object_mode.click()
    page.mouse.click(*screen(page, [cx, cy]))
    assert page.locator("#objects > *").count() == 0, "object erase removes the chosen whole circle"
    page.locator("#undo").click()
    assert circle.count() == 1
    eraser.click()
    assert object_mode.get_attribute("aria-pressed") == "true"
    local_mode.click()
    page.mouse.click(*screen(page, [cx + radius, cy]))
    return cx, cy, radius


def check_sweep_and_cancel(page):
    page.locator("#add-page").click()
    page.locator('button[data-tool="pen"]').click()
    for y in (180, 320):
        draw_line(page, [300, y], [800, y])
    page.locator('button[data-tool="eraser"]').click()
    draw_line(page, [550, 100], [550, 390])
    for y in (180, 320):
        assert ink_at(page, 350, y) and not ink_at(page, 550, y) and ink_at(page, 750, y)
    page.locator("#undo").click()
    assert all(ink_at(page, 550, y) for y in (180, 320)), "undo the entire sweep together"
    page.locator("#redo").click()
    assert all(not ink_at(page, 550, y) for y in (180, 320))

    # Losing pointer capture before pointerup must cancel the incomplete transaction.
    board = page.locator("#board")
    board.evaluate("""el => el.addEventListener('pointerdown', e => {
        el.dataset.testPointer = String(e.pointerId);
    }, { once: true })""")
    page.mouse.move(*screen(page, [700, 180]))
    page.mouse.down()
    assert not ink_at(page, 700, 180)
    board.evaluate("el => el.releasePointerCapture(Number(el.dataset.testPointer))")
    page.mouse.move(*screen(page, [702, 180]))
    page.mouse.up()
    assert ink_at(page, 700, 180), "interrupted erase must restore the board"


def check_pen_and_touch(page):
    page.locator("#larger").click()
    session = page.context.new_cdp_session(page)
    x, y = screen(page, [410, 320])
    for action in ("mousePressed", "mouseReleased"):
        session.send("Input.dispatchMouseEvent", {"type": action, "x": x, "y": y, "button": "left",
                     "buttons": int(action == "mousePressed"), "clickCount": 1, "pointerType": "pen"})
    x, y = screen(page, [690, 320])
    session.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
    session.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
    session.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
    session.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
    session.detach()
    assert not ink_at(page, 410, 320) and not ink_at(page, 690, 320)
    assert ink_at(page, 450, 320) and ink_at(page, 650, 320)


def check_compound_outlines(page):
    page.locator("#add-page").click()
    page.locator("#component-library").click()
    page.locator('[data-component="arrow"]').click()
    draw_line(page, [300, 180], [800, 180])
    assert ink_at(page, 720, 136), "the arrowhead extends above the shaft"
    page.locator('button[data-tool="eraser"]').click()
    page.mouse.click(*screen(page, [720, 136]))
    assert not ink_at(page, 720, 136) and ink_at(page, 720, 224) and ink_at(page, 450, 180)

    page.locator("#component-library").click()
    page.locator('[data-component="grid"]').click()
    draw_line(page, [350, 280], [750, 472])
    # The first two vertical grid lines are at 10% and 30% of the placed frame.
    assert ink_at(page, 390, 350) and ink_at(page, 470, 350)
    page.locator('button[data-tool="eraser"]').click()
    page.mouse.click(*screen(page, [390, 350]))
    assert not ink_at(page, 390, 350) and ink_at(page, 470, 350)
    assert page.locator('#objects [stroke-width="2.3"]').count() > 1, "uncut grid lines retain their weight"


def exercise(page):
    page.set_viewport_size({"width": 1600, "height": 900})
    check_default_lesson(page)
    check_ink_click(page)
    cx, cy, radius = check_circle_and_modes(page)
    check_sweep_and_cancel(page)
    check_pen_and_touch(page)
    page.locator("#doc-menu").click()
    page.get_by_role("button", name="保存板书", exact=True).click()
    expect(page.locator("#notice")).to_have_text("已保存随堂板书.rnote", timeout=12000)
    last_page = page.locator("#pages").inner_text()
    page.reload()
    expect(page.locator("#pages")).to_have_text(last_page)
    assert ink_at(page, 350, 320) and not ink_at(page, 410, 320) and not ink_at(page, 550, 320)
    page.locator("#prev").click()
    assert not ink_at(page, cx + radius, cy) and ink_at(page, cx - radius, cy), "saved circle gap survives reopening"
    while page.locator("#prev").is_enabled():
        page.locator("#prev").click()
    check_erased_lesson(page)
    check_compound_outlines(page)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    args = parser.parse_args()
    with sync_playwright() as api:
        browser = api.chromium.connect_over_cdp(args.cdp)
        board = next(p for c in browser.contexts for p in c.pages if p.url == "http://classroom.localhost/index.html")
        exercise(board)
