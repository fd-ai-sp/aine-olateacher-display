"""Exercise the classroom toolbar in a running disposable WebView2 board."""
import argparse
from io import BytesIO
from PIL import Image
from playwright.sync_api import expect, sync_playwright

from check_components import items, screen
from check_eraser import draw_line


def choice(page, name):
    return page.get_by_role("button", name=name, exact=True)


def exercise(page, native=True):
    page.set_viewport_size({"width": 1600, "height": 900})
    page.locator("#add-page").click()
    choice(page, "橡皮").click()
    expect(choice(page, "分段擦")).to_have_attribute("aria-pressed", "true", timeout=1500)
    expect(choice(page, "整对象擦")).to_be_visible()
    choice(page, "分段擦").click()
    choice(page, "画笔").click()
    for name in ["实线笔", "马克笔", "纹理笔"]:
        expect(choice(page, name)).to_be_visible()
    choice(page, "马克笔").click()
    draw_line(page, [180, 100], [430, 100], steps=6)
    assert items(page)[-1]["brush"] == "marker"
    choice(page, "画笔").click()
    choice(page, "纹理笔").click()
    draw_line(page, [180, 165], [430, 165], steps=6)
    assert items(page)[-1]["brush"] == "textured"
    page.locator("#colors").click()
    expect(choice(page, "金黄")).to_be_visible()
    expect(page.get_by_label("自选笔色")).to_be_attached()
    choice(page, "金黄").click()
    check_shapes_and_text(page)
    check_selection_and_assist(page)
    check_reopen_and_dock(page)
    check_filled_erase(page)
    check_native_constructions(page)
    check_every_shape_and_selection(page)
    if native:
        check_native_brush_render(page)

def check_native_brush_render(page):
    page.set_viewport_size({"width":1280,"height":800})
    page.locator("#add-page").click()
    choice(page,"画笔").click()
    choice(page,"纹理笔").click()
    choice(page,"画笔").click()
    choice(page,"画笔设置").click()
    page.get_by_label("笔迹建模").select_option("modeled")
    page.get_by_label("压感曲线").select_option("sqrt")
    page.get_by_label("颗粒分布").select_option("Uniform")
    page.keyboard.press("Escape")
    path = [(220,115,.24),(258,99,.38),(290,135,.48),(327,156,.7),(367,123,.85),(410,114,.63)]
    def clip():
        ax,ay = screen(page,[198,80])
        bx,by = screen(page,[432,180])
        return Image.open(BytesIO(page.screenshot(clip={"x":ax,"y":ay,"width":bx-ax,"height":by-ay}))).convert("RGB")
    before = clip()
    session = page.context.new_cdp_session(page)
    for i,(x,y,force) in enumerate(path):
        x,y = screen(page,[x,y])
        session.send("Input.dispatchMouseEvent",{
            "type":"mousePressed" if i==0 else "mouseMoved","pointerType":"pen","x":x,"y":y,
            "buttons":1,"button":"left" if i==0 else "none","force":force,"clickCount":int(i==0)})
    session.send("Input.dispatchMouseEvent",{"type":"mouseReleased","pointerType":"pen","x":x,"y":y,"button":"left","buttons":0,"clickCount":1})
    session.detach()
    expect(page.locator("#objects [data-native-art]")).to_have_count(1,timeout=5000)
    assert page.evaluate("nativeArt.get(page().items[0]).result.centerline.length") >= 3
    obj = items(page)[0]
    assert obj["builder"] == "modeled" and obj["distribution"] == "Uniform" and max(p["pressure"] for p in obj["pts"]) > .8
    after = clip()
    different = sum(1 for a,b in zip(before.getdata(),after.getdata()) if max(abs(x-y) for x,y in zip(a,b))>12)
    assert different>65, "the native texture must visibly paint the selected world coordinates"
    choice(page,"选择").click()
    choice(page,"选区操作").click()
    choice(page,"全选").click()
    choice(page,"反转亮度").click()
    page.wait_for_function("c => page().items[0].color !== c",arg=obj["color"])
    page.keyboard.press("Escape")
    page.locator("#undo").click()
    assert items(page)[0]["color"] == obj["color"]

def check_every_shape_and_selection(page):
    page.locator("#add-page").click()
    cases = [
        ("基础", "直线","line",2), ("基础","箭头","arrow",2), ("基础","矩形","rect",2),
        ("基础","焦点椭圆","foci_ellipse",3), ("坐标","二维坐标系","coord_system_2d",2),
        ("坐标","三维坐标系","coord_system_3d",2), ("坐标","单象限","quadrant_coord_system_2d",2),
        ("曲线","二次贝塞尔","quadbez",3), ("曲线","三次贝塞尔","cubbez",4),
        ("曲线","折线","polyline",3), ("曲线","多边形","polygon",3)
    ]
    for i,(tab,label,kind,count) in enumerate(cases):
        open_more(page,"形状")
        choice(page,tab).click()
        choice(page,label).click()
        x,y = 140 + (i%4)*185, 85 + (i//4)*125
        if count == 2:
            draw_line(page,[x,y],[x+70,y+44])
        else:
            for dx,dy in [(0,0),(35,35),(65,14),(75,55)][:count]:
                click_point(page,x+dx,y+dy)
            if kind in ("polygon","polyline"): page.keyboard.press("Enter")
        assert len(items(page)) == i+1 and items(page)[-1]["kind"] == kind, label
    choice(page,"选择").click()
    choice(page,"套索").click()
    page.mouse.move(*screen(page,[115,65]))
    page.mouse.down()
    for x,y in [(231,66),(234,153),(113,151),(115,65)]:
        page.mouse.move(*screen(page,[x,y]),steps=3)
    page.mouse.up()
    choice(page,"选择").click()
    choice(page,"选区操作").click()
    choice(page,"复制选区").click()
    assert len(items(page)) == len(cases)+1
    page.keyboard.press("Escape")
    page.locator("#undo").click()
    choice(page,"选择").click()
    choice(page,"划线选择").click()
    draw_line(page,[165,66],[165,152])
    page.keyboard.press("Delete")
    assert len(items(page)) == len(cases)-1

def check_native_constructions(page):
    page.locator("#add-page").click()
    open_more(page,"形状")
    choice(page,"基础").click()
    choice(page,"网格").click()
    draw_line(page,[160,100],[200,130])
    assert items(page) == [], "the first drag sizes a single cell"
    draw_line(page,[205,134],[330,198])
    result = items(page)[0]
    assert result["kind"] == "grid" and len(result["segments"]) == 9, "4 columns and 3 rows"
    open_more(page,"形状")
    choice(page,"椭圆").click()
    draw_line(page,[580,190],[625,220])
    center = items(page)[1]["pts"][0]
    assert abs(center["x"]-580)<1.5 and abs(center["y"]-190)<1.5


def check_filled_erase(page):
    page.set_viewport_size({"width": 1280, "height": 800})
    page.locator("#add-page").click()
    open_more(page, "形状")
    choice(page, "基础").click()
    choice(page, "样式").click()
    choice(page, "填充").click()
    choice(page, "样式").click()
    choice(page, "矩形").click()
    draw_line(page,[220,120],[640,330])
    def pixel(x,y):
        px,py = screen(page,[x,y])
        return Image.open(BytesIO(page.screenshot())).convert("RGB").getpixel((round(px),round(py)))
    center = pixel(420,220)
    neighbor = pixel(360,220)
    choice(page,"橡皮").click()
    choice(page,"分段擦").click()
    click_point(page,420,220)
    assert pixel(420,220) != center and pixel(360,220) == neighbor, "a split erase must cut only the touched fill"
    page.locator("#undo").click()
    assert pixel(420,220) == center

def open_more(page, section):
    choice(page, "更多").click()
    choice(page, section).click()


def click_point(page, x, y):
    page.mouse.click(*screen(page, [x, y]))


def check_shapes_and_text(page):
    page.locator("#add-page").click()
    open_more(page, "形状")
    for tab, names in [
        ("基础", ["直线", "箭头", "矩形", "网格", "椭圆", "焦点椭圆"]),
        ("坐标", ["二维坐标系", "三维坐标系", "单象限"]),
        ("曲线", ["二次贝塞尔", "三次贝塞尔", "折线", "多边形"]),
    ]:
        choice(page, tab).click()
        for name in names:
            expect(choice(page, name)).to_be_visible()
    choice(page, "样式").click()
    page.get_by_label("笔触", exact=True).select_option("rough")
    choice(page, "样式").click()
    choice(page, "多边形").click()
    page.locator("#colors").click()
    page.get_by_label("自选笔色").fill("#7849a0")
    for x,y in [(190,120),(330,120),(240,205)]:
        click_point(page,x,y)
    page.keyboard.press("Enter")
    obj = items(page)[0]
    assert obj["kind"] == "polygon" and len(obj["pts"]) == 3 and obj["shapeStyle"] == "rough" and obj["color"] == "#7849a0"
    open_more(page, "文字")
    choice(page, "粗体").click()
    choice(page, "居中").click()
    click_point(page,520,110)
    editor = page.get_by_role("textbox",name="板书文字")
    editor.fill("∠A + ∠B = 90°\n第一步")
    editor.press("Control+Enter")
    text = items(page)[1]
    assert text["text"].endswith("第一步") and text["textStyle"]["bold"] and text["textStyle"]["align"] == "center"


def check_selection_and_assist(page):
    choice(page, "选择").click()
    choice(page, "矩形框选").click()
    draw_line(page,[100,60],[1030,330],steps=5)
    choice(page,"选择").click()
    choice(page,"选区操作").click()
    choice(page,"复制选区").click()
    assert len(items(page)) == 4, "both enclosed objects must be duplicated"
    page.keyboard.press("Escape")
    page.locator("#undo").click()
    assert len(items(page)) == 2
    old_y = items(page)[0]["pts"][0]["y"]
    open_more(page,"辅助")
    choice(page,"纵向留白").click()
    draw_line(page,[110,75],[110,125],steps=5)
    assert abs(items(page)[0]["pts"][0]["y"] - old_y - 50) < 2
    page.locator("#undo").click()
    assert abs(items(page)[0]["pts"][0]["y"] - old_y) < 0.01
    open_more(page,"辅助")
    choice(page,"激光笔").click()
    draw_line(page,[200,320],[400,320],steps=4)
    assert len(items(page)) == 2
    expect(page.locator("#laser-trails > *")).to_have_count(0,timeout=2300)
    open_more(page,"辅助")
    choice(page,"平移").click()
    before = screen(page,[200,200])
    draw_line(page,[200,200],[270,235],steps=5)
    after = screen(page,[200,200])
    assert after[0] > before[0]+30 and after[1] > before[1]+10
    open_more(page,"辅助")
    choice(page,"缩放").click()
    click_point(page,200,200)
    assert page.locator("#scale").inner_text() != "100%"


def check_reopen_and_dock(page):
    scene = page.evaluate("JSON.parse(snapshot())")
    page.locator("#doc-menu").click()
    choice(page,"保存板书").click()
    page.reload()
    page.wait_for_function("typeof model !== 'undefined' && model.pages[model.page].items.some(i=>i.type==='text')")
    assert items(page) == scene["pages"][scene["page"]]["items"]
    saved = next(o for o in items(page) if o["type"] == "text")
    x,y = saved["pts"][0]["x"],saved["pts"][0]["y"]
    page.mouse.dblclick(*screen(page,[x+45,y+18]))
    editor=page.get_by_role("textbox",name="板书文字")
    expect(editor).to_have_value(saved["text"])
    editor.fill(saved["text"]+"（已核对）")
    editor.press("Control+Enter")
    edited=next(o for o in items(page) if o["id"] == saved["id"])
    assert edited["text"].endswith("（已核对）") and edited["textStyle"] == saved["textStyle"]
    for width in [800,390]:
        page.set_viewport_size({"width":width,"height":720})
        for selector in ["[data-menu=select]", "[data-menu=pen]", "#colors", "#eraser", "#more-tools"]:
            trigger = page.locator(selector)
            trigger.click()
            popup = page.locator(".tool-popup:visible")
            expect(popup).to_have_count(1)
            b,p = trigger.bounding_box(),popup.bounding_box()
            assert 0 <= p["x"] and p["x"]+p["width"] <= width+1 and 2 < b["y"]-p["y"]-p["height"] < 18
            page.keyboard.press("Escape")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    args = parser.parse_args()
    with sync_playwright() as api:
        browser = api.chromium.connect_over_cdp(args.cdp)
        board = next(p for c in browser.contexts for p in c.pages if p.url == "http://classroom.localhost/index.html")
        exercise(board)
