"""Verify that the Windows portable startup card stays visible until the board opens."""
import argparse
import ctypes
from ctypes import wintypes as W
import os
from pathlib import Path
import shutil
import subprocess
import time


user = ctypes.WinDLL("user32")
kernel = ctypes.WinDLL("kernel32")
enumerate_window = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
user.EnumWindows.argtypes = [enumerate_window, W.LPARAM]
user.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
user.IsWindowVisible.argtypes = user.IsZoomed.argtypes = [W.HWND]
user.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
user.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
kernel.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
kernel.OpenProcess.restype = W.HANDLE
kernel.QueryFullProcessImageNameW.argtypes = [W.HANDLE, W.DWORD, W.LPWSTR, ctypes.POINTER(W.DWORD)]
kernel.CloseHandle.argtypes = [W.HANDLE]


def process_path(pid):
    handle = kernel.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
    if handle:
        try:
            path = ctypes.create_unicode_buffer(4096)
            length = W.DWORD(len(path))
            if kernel.QueryFullProcessImageNameW(handle, 0, path, ctypes.byref(length)):
                return Path(path.value)
        finally:
            kernel.CloseHandle(handle)
    return None


def visible_windows(launcher_pid, scratch):
    windows = {}

    @enumerate_window
    def record(hwnd, _):
        if not user.IsWindowVisible(hwnd):
            return True
        title = ctypes.create_unicode_buffer(120)
        user.GetWindowTextW(hwnd, title, len(title))
        if "欧拉白板" not in title.value:
            return True
        pid = W.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == launcher_pid:
            windows[hwnd] = "launcher card"
        else:
            executable = process_path(pid.value)
            if executable and executable.name == "OlaWhiteboard.exe" and executable.is_relative_to(scratch):
                windows[hwnd] = "whiteboard" if user.IsZoomed(hwnd) else "app card"
        return True

    user.EnumWindows(record, 0)
    return windows


def verify(package, run_root, document=None):
    run_root = run_root.resolve()
    run_root.mkdir()
    scratch = run_root / "scratch"
    scratch.mkdir()
    exe = shutil.copy2(package, run_root)
    args = [exe]
    if document:
        args.append(shutil.copy2(document, run_root / "测试 板书.rnote"))
    env = {**os.environ, "TEMP": str(scratch), "TMP": str(scratch)}
    start = time.monotonic()
    launcher = subprocess.Popen(args, cwd=run_root, env=env)
    windows, seen, gaps = {}, set(), []
    gap_start, board_handle = None, None
    try:
        while time.monotonic() - start < 60:
            current = visible_windows(launcher.pid, scratch)
            elapsed = time.monotonic() - start
            for hwnd in current.keys() - windows.keys():
                print(f"{elapsed:.3f}s shown: {current[hwnd]}", flush=True)
            for hwnd in windows.keys() - current.keys():
                print(f"{elapsed:.3f}s hidden: {windows[hwnd]}", flush=True)
            windows = current
            if not current and seen and gap_start is None:
                gap_start = elapsed
            if current and gap_start is not None:
                gaps.append((round(gap_start, 3), round(elapsed, 3)))
                gap_start = None
            seen.update((hwnd, kind) for hwnd, kind in current.items())
            board_handle = next((hwnd for hwnd, kind in current.items() if kind == "whiteboard"), None)
            if board_handle and len(current) == 1:
                break
            assert launcher.poll() is None, f"Launcher exited early ({launcher.returncode})"
            time.sleep(.012)
        assert board_handle and len(windows) == 1, "Expected the whiteboard with no startup card remaining"
        assert not gaps, f"Startup card disappeared before the whiteboard opened: {gaps} seconds"
        assert sorted(kind for _, kind in seen) == ["launcher card", "whiteboard"], seen
        assert launcher.poll() is None, "Launcher exited while the whiteboard was still open"
        assert user.PostMessageW(board_handle, 0x0010, 0, 0)  # WM_CLOSE
        board_handle = None
        assert launcher.wait(timeout=35) == 0
        assert not list(scratch.rglob("OlaWhiteboard.exe")), "Portable files survived the launcher exit"
    finally:
        if board_handle:
            user.PostMessageW(board_handle, 0x0010, 0, 0)
            try:
                launcher.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
        if launcher.poll() is None:
            subprocess.run(["taskkill", "/PID", str(launcher.pid), "/T", "/F"], capture_output=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("run_root", type=Path, help="A new directory for the disposable app and data")
    parser.add_argument("--document", type=Path, help="An existing classroom board to open")
    args = parser.parse_args()
    verify(args.package, args.run_root, args.document)
