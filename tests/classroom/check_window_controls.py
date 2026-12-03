"""Verify Windows caption hit-testing, double-clicks and both maximize button states in a disposable board."""
import argparse
import ctypes
from ctypes import wintypes as W
import time

from playwright.sync_api import expect, sync_playwright

user = ctypes.windll.user32
user.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, ctypes.POINTER(W.WPARAM)]
user.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
user.SetWindowPos.argtypes = [W.HWND, W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.UINT]
enum_proc = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
WM_NCHITTEST, WM_NCLBUTTONDBLCLK, HTCAPTION = 0x84, 0xA3, 2


def native_window(pid):
    windows = []

    @enum_proc
    def visit(hwnd, _):
        process = W.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(process))
        if process.value == pid and user.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(80)
            user.GetWindowTextW(hwnd, title, len(title))
            if title.value == "欧拉白板":
                windows.append(hwnd)
        return True

    user.EnumWindows(visit, 0)
    assert len(windows) == 1, "expected the specified classroom window"
    return windows[0]


def caption_at(page, hwnd, selector):
    # WebView2 creates native hit regions above its renderer. Query only this app's
    # child windows so tests never click another program or move the teacher's cursor.
    x, y, w, h = page.evaluate("""selector => {
        const b=document.querySelector(selector).getBoundingClientRect();
        const x=selector==='.header' ? (document.querySelector('.brand').getBoundingClientRect().right +
            document.querySelector('.top-actions').getBoundingClientRect().left)/2 : b.x+b.width/2;
        return [x,b.y+b.height/2,innerWidth,innerHeight];
    }""", selector)
    client = W.RECT()
    user.GetClientRect(hwnd, ctypes.byref(client))
    point = W.POINT(round(x * client.right / w), round(y * client.bottom / h))
    user.ClientToScreen(hwnd, ctypes.byref(point))
    position = ((point.y & 0xFFFF) << 16) | (point.x & 0xFFFF)
    captions = []

    @enum_proc
    def child(win, _):
        rect = W.RECT()
        user.GetWindowRect(win, ctypes.byref(rect))
        if rect.left <= point.x < rect.right and rect.top <= point.y < rect.bottom:
            result = W.WPARAM()
            responded = user.SendMessageTimeoutW(win, WM_NCHITTEST, 0, position, 2, 500, ctypes.byref(result))
            if responded and result.value == HTCAPTION:
                captions.append(win)
        return True

    user.EnumChildWindows(hwnd, child, 0)
    return (captions[0] if captions else None), position


def state(page, hwnd, maximized):
    label = "还原窗口" if maximized else "最大化窗口"
    button = page.locator("#full")
    expect(button).to_have_attribute("aria-label", label)
    expect(button).to_have_attribute("title", label)
    assert bool(user.IsZoomed(hwnd)) == maximized
    return button.inner_html()


def double_click_caption(page, hwnd):
    for _ in range(30):
        caption, point = caption_at(page, hwnd, ".header")
        if caption:
            assert user.PostMessageW(caption, WM_NCLBUTTONDBLCLK, HTCAPTION, point)
            return
        time.sleep(.04)
    raise AssertionError("blank title bar is missing the native draggable caption region")


def verify(page, hwnd):
    # On cold start a maximized WebView must cover the same area as its native input window.
    if user.IsZoomed(hwnd):
        client = W.RECT()
        assert user.GetClientRect(hwnd, ctypes.byref(client))
        page.wait_for_function("""([w, h]) =>
            Math.abs(innerWidth * devicePixelRatio - w) <= 2 &&
            Math.abs(innerHeight * devicePixelRatio - h) <= 2""",
            arg=[client.right, client.bottom], timeout=5000)
    user.ShowWindow(hwnd, 9)  # SW_RESTORE
    assert user.SetWindowPos(hwnd, None, 100, 100, 1700, 920, 0x14)
    page.wait_for_timeout(300)
    normal_icon = state(page, hwnd, False)
    for selector, panel, close in [
        ("#doc-menu", "#modal", "#modal-close"), ("#pair", "#modal", "#modal-close"),
        ("#library", "#drawer", "#drawer-close"), ("#component-library", "#catalog", "#catalog-close"),
    ]:
        assert caption_at(page, hwnd, selector)[0] is None, selector
        page.locator(selector).click()
        expect(page.locator(panel)).to_be_visible()
        page.locator(close).click()
    assert caption_at(page, hwnd, "#full")[0] is None
    page.locator("#full").click()
    restore_icon = state(page, hwnd, True)
    assert normal_icon != restore_icon
    page.locator("#full").click()
    assert state(page, hwnd, False) == normal_icon
    # Repeat: GTK recalculates Win32 styles when returning to normal.
    for maximized in [True, False, True, False]:
        double_click_caption(page, hwnd)
        assert state(page, hwnd, maximized) == (restore_icon if maximized else normal_icon)
        page.wait_for_timeout(120)
    user.ShowWindow(hwnd, 3)  # SW_MAXIMIZE from outside the WebView
    state(page, hwnd, True)
    user.ShowWindow(hwnd, 9)
    state(page, hwnd, False)
    print("Native draggable caption, four double-click transitions, maximize button, OS state changes and header actions passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cdp", required=True)
    parser.add_argument("--pid", required=True, type=int)
    args = parser.parse_args()
    user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    with sync_playwright() as api:
        browser = api.chromium.connect_over_cdp(args.cdp)
        board = next(p for ctx in browser.contexts for p in ctx.pages if p.url == "http://classroom.localhost/index.html")
        verify(board, native_window(args.pid))
