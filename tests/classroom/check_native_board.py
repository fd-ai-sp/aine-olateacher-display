"""Check that the Windows whiteboard opens natively and round-trips a board."""
import argparse
import ctypes
from ctypes import wintypes as W
import gzip
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

import psutil


USER = ctypes.WinDLL("user32")
ENUM_WINDOWS = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
USER.EnumWindows.argtypes = [ENUM_WINDOWS, W.LPARAM]
USER.IsWindowVisible.argtypes = [W.HWND]
USER.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
USER.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
USER.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
USER.SetForegroundWindow.argtypes = [W.HWND]
USER.GetForegroundWindow.restype = W.HWND
USER.AttachThreadInput.argtypes = [W.DWORD, W.DWORD, W.BOOL]
USER.BringWindowToTop.argtypes = [W.HWND]
USER.PeekMessageW.argtypes = [ctypes.POINTER(W.MSG), W.HWND, W.UINT, W.UINT, W.UINT]
KERNEL = ctypes.WinDLL("kernel32")
KERNEL.GetCurrentThreadId.restype = W.DWORD
USER.GetClientRect.argtypes = [W.HWND, ctypes.POINTER(W.RECT)]
USER.ClientToScreen.argtypes = [W.HWND, ctypes.POINTER(W.POINT)]
USER.GetAncestor.argtypes = [W.HWND, W.UINT]
USER.GetAncestor.restype = W.HWND
USER.WindowFromPoint.argtypes = [W.POINT]
USER.WindowFromPoint.restype = W.HWND
USER.SetWindowPos.argtypes = [W.HWND, W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.UINT]
USER.SetProcessDPIAware()


def visible_boards(pids):
    boards = {}

    @ENUM_WINDOWS
    def capture(hwnd, _):
        if USER.IsWindowVisible(hwnd):
            pid = W.DWORD()
            USER.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if pid.value in pids:
                title = ctypes.create_unicode_buffer(512)
                USER.GetWindowTextW(hwnd, title, len(title))
                if title.value:
                    boards[hwnd] = title.value
        return True

    USER.EnumWindows(capture, 0)
    return boards


def strokes(path):
    with gzip.open(path, "rt", encoding="utf-8") as stream:
        saved = json.load(stream)["data"]["engine_snapshot"]
    return [entry["value"] for entry in saved["stroke_components"] if entry.get("value")]


def control_key(key):
    USER.keybd_event(0x11, 0, 0, 0)
    USER.keybd_event(key, 0, 0, 0)
    USER.keybd_event(key, 0, 2, 0)
    USER.keybd_event(0x11, 0, 2, 0)


def edit_and_save(hwnd, document):
    before = strokes(document)
    time.sleep(0.8)
    width = min(1500, USER.GetSystemMetrics(0) - 40)
    height = min(1100, USER.GetSystemMetrics(1) - 80)
    # Keep the disposable board in front while driving real input on this desktop.
    assert USER.SetWindowPos(hwnd, -1, 20, 20, width, height, 0x0040)
    # An external test process normally cannot activate a window it did not create.
    # Link its input queue very briefly and always detach before sending test input.
    msg = W.MSG()
    USER.PeekMessageW(ctypes.byref(msg), None, 0, 0, 0)
    foreground = USER.GetForegroundWindow()
    thread = USER.GetWindowThreadProcessId(foreground, None) if foreground else 0
    ours = KERNEL.GetCurrentThreadId()
    attached = thread and thread != ours and USER.AttachThreadInput(ours, thread, True)
    try:
        USER.BringWindowToTop(hwnd)
        USER.SetForegroundWindow(hwnd)
    finally:
        if attached:
            USER.AttachThreadInput(ours, thread, False)
    time.sleep(0.6)
    assert USER.GetForegroundWindow() == hwnd, "The test board must own keyboard focus"
    client = W.RECT()
    corner = W.POINT(0, 0)
    assert USER.GetClientRect(hwnd, ctypes.byref(client))
    assert USER.ClientToScreen(hwnd, ctypes.byref(corner))
    control_key(ord("1"))  # Rnote's brush shortcut.
    time.sleep(0.25)
    start = corner.x + round(client.right * 0.43)
    y = corner.y + round(client.bottom * 0.58)
    target = USER.WindowFromPoint(W.POINT(start, y))
    assert USER.GetAncestor(target, 2) == hwnd, "The board canvas is covered"
    USER.SetCursorPos(start, y)
    time.sleep(0.15)
    target = USER.WindowFromPoint(W.POINT(start, y))
    assert USER.GetAncestor(target, 2) == hwnd, "The board canvas lost focus"
    USER.mouse_event(2, 0, 0, 0, 0)  # MOUSEEVENTF_LEFTDOWN
    time.sleep(0.10)
    for step in range(1, 18):
        USER.SetCursorPos(start + step * 5, y + step)
        time.sleep(0.018)
    USER.mouse_event(4, 0, 0, 0, 0)  # MOUSEEVENTF_LEFTUP
    time.sleep(0.35)
    assert USER.GetForegroundWindow() == hwnd, "The test board must own keyboard focus"
    control_key(ord("S"))
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        after = strokes(document)
        if len(after) > len(before):
            assert sum("brushstroke" in stroke for stroke in after) > sum(
                "brushstroke" in stroke for stroke in before
            ), "The added native pen stroke must be saved"
            expected = {key for stroke in before for key in stroke}
            assert expected <= {key for stroke in after for key in stroke}, (
                "Old native object types must survive the round trip"
            )
            print(f"Saved native stroke ({len(before)} → {len(after)} objects)", flush=True)
            return
        time.sleep(0.2)
    raise AssertionError("The saved document did not contain the new brush stroke")


def run_native(application, run_root, document=None, edit=False):
    run_root = run_root.resolve()
    run_root.mkdir()
    data = run_root / "data"
    data.mkdir()
    scratch = run_root / "scratch"
    scratch.mkdir()
    env = {
        **os.environ,
        "APPDATA": str(data),
        "LOCALAPPDATA": str(data),
        "TEMP": str(scratch),
        "TMP": str(scratch),
        "XDG_CACHE_HOME": str(data),
        "XDG_CONFIG_HOME": str(data),
        "XDG_DATA_HOME": str(data),
        "GSETTINGS_BACKEND": "memory",
    }
    args = [application.resolve()]
    copied_document = None
    title = "欧拉白板"
    if document:
        title = "测试 板书"
        copied_document = Path(shutil.copy2(document, run_root / (title + document.suffix)))
        args.append(copied_document)
    launcher = subprocess.Popen(args, cwd=run_root, env=env)
    root = psutil.Process(launcher.pid)
    windows = {}
    try:
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            assert launcher.poll() is None, f"Whiteboard exited ({launcher.returncode})"
            descendants = root.children(recursive=True)
            assert not any(
                child.name().lower() == "msedgewebview2.exe" for child in descendants
            ), "The normal whiteboard entry still starts WebView2"
            pids = {
                child.pid for child in descendants
                if child.name().lower() in {"olawhiteboard.exe", "rnote.exe"}
            }
            if "portable" not in application.stem.lower():
                pids.add(launcher.pid)
            windows = visible_boards(pids)
            board = next((hwnd for hwnd, current in windows.items() if title in current), None)
            if board:
                print("Native whiteboard window is visible", flush=True)
                if edit:
                    assert copied_document is not None
                    edit_and_save(board, copied_document)
                return copied_document
            time.sleep(0.2)
        raise AssertionError("No native whiteboard window became visible")
    finally:
        for hwnd in windows:
            USER.PostMessageW(hwnd, 0x0010, 0, 0)
        try:
            launcher.wait(timeout=8)
        except subprocess.TimeoutExpired:
            subprocess.run(
                ["taskkill", "/PID", str(launcher.pid), "/T", "/F"], capture_output=True
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("application", type=Path)
    parser.add_argument("run_root", type=Path, help="A new directory for disposable data")
    parser.add_argument("--document", type=Path, help="A board saved by the previous release")
    parser.add_argument("--round-trip", action="store_true", help="Draw, save, and reopen an isolated copy")
    options = parser.parse_args()
    if options.round_trip and options.document is None:
        parser.error("--round-trip requires --document")
    saved = run_native(options.application, options.run_root, options.document, options.round_trip)
    if options.round_trip:
        reopened = run_native(options.application, options.run_root / "reopen", saved)
        assert strokes(reopened) == strokes(saved), "Reopened file must keep the saved stroke contents"
