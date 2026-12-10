"""Lets a second copy of Half-Life: Alyx start on this machine (Windows only).

The game refuses a second copy ("Only one instance of the game can be running
at one time.") by holding a named mutex, hlvr_singleton_mutex. The -allowmultiple
launch option does not get past it. This script closes that one handle inside a
running hlvr.exe, so the next copy can create the mutex itself and start.

    python tools/close_instance_lock.py PID      (PID of a running hlvr.exe)

It touches nothing on disk and only the one mutex handle in the given process.
Exit code 0 when the handle was found and closed, 1 when it was not found.
See docs/research/testing-without-vr.md.
"""
import ctypes
import ctypes.wintypes as wt
import sys

MUTEX_NAME = "hlvr_singleton_mutex"

ntdll = ctypes.WinDLL("ntdll")
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.OpenProcess.restype = wt.HANDLE
k32.GetCurrentProcess.restype = wt.HANDLE
k32.DuplicateHandle.argtypes = [wt.HANDLE, wt.HANDLE, wt.HANDLE, ctypes.POINTER(wt.HANDLE), wt.DWORD, wt.BOOL, wt.DWORD]

SystemExtendedHandleInformation = 64
ObjectNameInformation = 1
ObjectTypeInformation = 2
STATUS_INFO_LENGTH_MISMATCH = 0xC0000004
PROCESS_DUP_HANDLE = 0x0040
DUPLICATE_CLOSE_SOURCE = 0x1
DUPLICATE_SAME_ACCESS = 0x2


class HandleEntry(ctypes.Structure):
    _fields_ = [
        ("Object", ctypes.c_void_p),
        ("UniqueProcessId", ctypes.c_size_t),
        ("HandleValue", ctypes.c_size_t),
        ("GrantedAccess", wt.ULONG),
        ("CreatorBackTraceIndex", wt.USHORT),
        ("ObjectTypeIndex", wt.USHORT),
        ("HandleAttributes", wt.ULONG),
        ("Reserved", wt.ULONG),
    ]


class UnicodeString(ctypes.Structure):
    _fields_ = [("Length", wt.USHORT), ("MaximumLength", wt.USHORT), ("Buffer", ctypes.c_wchar_p)]


def handles_of(pid):
    size = 1 << 20
    while True:
        buf = ctypes.create_string_buffer(size)
        ret = ctypes.c_ulong()
        status = ntdll.NtQuerySystemInformation(SystemExtendedHandleInformation, buf, size, ctypes.byref(ret))
        if status & 0xFFFFFFFF == STATUS_INFO_LENGTH_MISMATCH:
            size = max(size * 2, ret.value + 65536)
            continue
        if status != 0:
            raise OSError(f"NtQuerySystemInformation failed: {status & 0xFFFFFFFF:#x}")
        break
    count = ctypes.c_size_t.from_buffer(buf).value
    entries = (HandleEntry * count).from_buffer(buf, ctypes.sizeof(ctypes.c_size_t) * 2)
    return [e.HandleValue for e in entries if e.UniqueProcessId == pid]


def query_string(handle, info_class):
    buf = ctypes.create_string_buffer(4096)
    ret = ctypes.c_ulong()
    if ntdll.NtQueryObject(handle, info_class, buf, len(buf), ctypes.byref(ret)) != 0:
        return ""
    us = UnicodeString.from_buffer(buf)
    return ctypes.wstring_at(us.Buffer, us.Length // 2) if us.Length else ""


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    pid = int(sys.argv[1])
    proc = k32.OpenProcess(PROCESS_DUP_HANDLE, False, pid)
    if not proc:
        print(f"cannot open process {pid} (error {ctypes.get_last_error()})")
        return 1
    me = k32.GetCurrentProcess()
    try:
        for hv in handles_of(pid):
            dup = wt.HANDLE()
            if not k32.DuplicateHandle(proc, wt.HANDLE(hv), me, ctypes.byref(dup), 0, False, DUPLICATE_SAME_ACCESS):
                continue
            try:
                # Type first: asking a pipe for its name can hang; a mutex ("Mutant") never does.
                if query_string(dup, ObjectTypeInformation) != "Mutant":
                    continue
                name = query_string(dup, ObjectNameInformation)
            finally:
                k32.CloseHandle(dup)
            if name.endswith("\\" + MUTEX_NAME):
                ok = k32.DuplicateHandle(proc, wt.HANDLE(hv), None, None, 0, False, DUPLICATE_CLOSE_SOURCE)
                print(f"{'closed' if ok else 'could not close'} {name} (handle {hv:#x}) in process {pid}")
                return 0 if ok else 1
    finally:
        k32.CloseHandle(proc)
    print(f"{MUTEX_NAME} not found in process {pid}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
