// Tiny Windows test application; no game/server/login required.
// Build two copies under different executable names to test shim scoping.
#define _WIN32_WINNT 0x0a00
#include <windows.h>
#include <stdio.h>
#include <wchar.h>
#ifdef EVENT_TEST
#include "pointer-events.h"
#endif

int wmain(void) {
    WCHAR path[32768];
    DWORD len = GetModuleFileNameW(NULL, path, 32768);
    if (len == 0 || len + wcslen(L".result") >= 32768) return 10;
    WCHAR *base = wcsrchr(path, L'\\');
    if (!base) return 11;
    ++base;
    BOOL child = !_wcsicmp(base, L"ProbeChild.exe");
    if (!child && _wcsicmp(base, L"OpenWatchLauncher.exe")) return 18;

    // GE's umu.exe starts us in a new console without inherited handles.
    // Report beside each probe image, independent of stdout and the Wine cwd.
    wcscpy(path + len, L".result");
    FILE *report = _wfopen(path, L"wb");
    if (!report) return 16;
    path[len] = L'\0';
    setvbuf(report, NULL, _IONBF, 0);
#ifdef NATIVE_CONTROL
    if (GetModuleHandleW(L"padmouse.dll")) return 37;
    return pointer_events(report);
#endif
    if (!GetModuleHandleW(L"padmouse.dll")) {
        fprintf(report, "FAIL: padmouse.dll not loaded\n");
        return 17;
    }
#ifdef EVENT_TEST
    if (!child) {
        int result=pointer_events(report);
        if (result) return result;
    }
#endif
    POINTER_INFO info;
    SetLastError(0);
    BOOL ok = GetPointerInfo(1, &info);
    DWORD error = GetLastError();
    if (child) {
        if (ok || error != ERROR_INVALID_PARAMETER) {
            fprintf(report, "FAIL: child GetPointerInfo returned %d, error %lu\n", ok, error);
            return 12;
        }
        fprintf(report, "PASS: child preserved original pointer failure\n");
        return 0;
    }
    if (!ok || info.pointerType != PT_MOUSE || info.pointerId != 1) {
        fprintf(report, "FAIL: launcher pointer data (GetLastError=%lu)\n", error);
        return 13;
    }
    fprintf(report, "PASS: launcher GetPointerInfo returned mouse data\n");
    wcscpy(base, L"ProbeChild.exe");  // child is shorter than the original file name
    STARTUPINFOW si = { .cb = sizeof(si) };
    PROCESS_INFORMATION pi = {0};
    if (!CreateProcessW(path, NULL, NULL, NULL, FALSE, 0, NULL, NULL, &si, &pi)) {
        fprintf(report, "FAIL: child launch (%lu)\n", (unsigned long)GetLastError());
        return 14;
    }
    DWORD wait = WaitForSingleObject(pi.hProcess, 30000);
    DWORD code = 15;
    if (wait == WAIT_OBJECT_0) GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    if (code != 0) {
        fprintf(report, "FAIL: child wait=%lu exit=%lu\n", wait, code);
        return 15;
    }
    fprintf(report, "PASS: child returned successfully in the same session\n");
    return 0;
}
