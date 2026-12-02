"""Check real frame selection and reversible geometry choices in a disposable Windows board."""
import argparse
import math

from playwright.sync_api import expect, sync_playwright

from check_components import drag, screen


# A centerline traced from a teacher's outline with a pointed top and rounded base.
OUTLINE = [
    (178, 183), (243, 137), (288, 92), (298, 90), (309, 98), (369, 190),
    (380, 229), (380, 262), (367, 287), (338, 303), (320, 308), (241, 308),
    (191, 293), (174, 280), (169, 260), (169, 229), (178, 183),
]


def exercise(page):
    page.set_viewport_size({"width": 1600, "height": 900})
    page.locator("#add-page").click()
    page.locator(".tool[data-tool=pen]").click()
    points = [screen(page, p) for p in OUTLINE]
    page.mouse.move(*points[0])
    page.mouse.down()
    for p in points[1:]:
        page.mouse.move(*p, steps=3)
    page.mouse.up()
    ink = page.locator("#objects > path")
    expect(ink).to_have_count(1)
    original = ink.get_attribute("d")
    color = ink.get_attribute("stroke")

    def frame():
        page.locator(".tool[data-tool=geo]").click()
        drag(page, screen(page, (145, 65)), screen(page, (407, 337)))
        menu = page.locator("#candidates")
        expect(menu).to_be_visible()
        for name in ("圆", "三角形", "保留原样"):
            expect(menu.get_by_role("button", name=name, exact=True)).to_be_visible()
        expect(ink).to_have_attribute("d", original)
        return menu

    frame().get_by_role("button", name="保留原样").click()
    expect(page.locator("#candidates")).to_be_hidden()
    expect(ink).to_have_attribute("d", original)
    for name in ("圆", "三角形"):
        frame().get_by_role("button", name=name, exact=True).click()
        expect(page.locator("#objects > *")).to_have_count(1)
        if name == "圆":
            fitted = page.locator("#objects > ellipse")
            expect(fitted).to_have_count(1)
            assert fitted.get_attribute("rx") == fitted.get_attribute("ry")
        else:
            fitted = page.locator("#objects > path")
            assert fitted.get_attribute("d").endswith("Z")
        expect(fitted).to_have_attribute("stroke", color)
        geometry_attribute = "rx" if name == "圆" else "d"
        geometry = fitted.get_attribute(geometry_attribute)
        page.locator("#undo").click()
        expect(ink).to_have_attribute("d", original)
        page.locator("#redo").click()
        expect(fitted).to_have_attribute(geometry_attribute, geometry)
        expect(page.locator("#objects > *")).to_have_count(1)
        page.locator("#undo").click()
        expect(ink).to_have_attribute("d", original)
    print("Framed teacher outline, both distinct shapes, keeping the ink, undo and redo passed")

    # Independent classroom drawings, including a cone whose base was drawn in one stroke.
    circle = [(270 + 70 * math.cos(i*math.tau/48), 282 + 16*math.sin(i*math.tau/48)) for i in range(49)]
    cases = [
        ("正方体", "cube", [[(190,171),(272,170),(273,253),(189,253),(190,171)],
                           [(190,171),(216,146),(300,145),(272,170)], [(300,145),(300,228),(273,253)]]),
        ("圆锥", "cone", [[(201,282),(269,140),(340,282)], circle]),
        ("直角梯形", "right_trapezoid", [[(191,261),(190,155),(274,156),(326,260),(191,261)]]),
    ]
    for name, kind, strokes in cases:
        page.locator("#add-page").click()
        page.locator(".tool[data-tool=pen]").click()
        for line in strokes:
            positions = [screen(page, p) for p in line]
            page.mouse.move(*positions[0])
            page.mouse.down()
            for p in positions[1:]:
                page.mouse.move(*p, steps=2)
            page.mouse.up()
        expect(page.locator("#objects > path")).to_have_count(len(strokes))
        page.locator(".tool[data-tool=geo]").click()
        drag(page, screen(page,(165,125)),screen(page,(355,310)))
        page.locator("#candidates:not([hidden]), #selected [data-handle]").first.wait_for()
        menu=page.locator("#candidates")
        if menu.is_visible():
            menu.get_by_role("button",name=name,exact=True).click()
        assert page.evaluate("page().items.map(o=>o.kind)")==[kind],name
        page.locator("#undo").click()
        expect(page.locator("#objects > path")).to_have_count(len(strokes))
        assert page.evaluate("page().items.every(o=>o.type==='ink')")
        page.locator("#redo").click()
        assert page.evaluate("page().items.map(o=>o.kind)")==[kind]
    print("Real pointer selections of a cube, cone and right trapezoid, undo and redo passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    with sync_playwright() as driver:
        browser = driver.chromium.connect_over_cdp(parser.parse_args().cdp)
        board = next(p for c in browser.contexts for p in c.pages if p.url == "http://classroom.localhost/index.html")
        exercise(board)
