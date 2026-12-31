// Tiny Windows test application; no game/server/login required.
// Build two copies under different executable names to test shim scoping.
#define _WIN32_WINNT 0x0a00
#include <windows.h>
#include <stdio.h>
#include <wchar.h>

int wmain(void) {
    WCHAR path[32768];
    DWORD len = GetModuleFileNameW(NULL, path, 32768);
    if (len == 0 || len >= 32768) return 10;
    WCHAR *base = wcsrchr(path, L'\\');
    if (!base) return 11;
    ++base;
    POINTER_INFO info;
    SetLastError(0);
    BOOL ok = GetPointerInfo(1, &info);
    if (!_wcsicmp(base, L"ProbeChild.exe")) {
        if (ok || GetLastError() != ERROR_INVALID_PARAMETER) {
            fprintf(stderr, "FAIL: non-launcher GetPointerInfo semantics changed\n");
            return 12;
        }
        puts("PASS: child preserved original pointer failure");
        return 0;
    }
    if (!ok || info.pointerType != PT_MOUSE || info.pointerId != 1) {
        fprintf(stderr, "FAIL: launcher shim was not loaded (GetLastError=%lu)\n",
                (unsigned long)GetLastError());
        return 13;
    }
    puts("PASS: launcher GetPointerInfo returned mouse data");
    fflush(stdout);
    wcscpy(base, L"ProbeChild.exe");  // child is shorter than the original file name
    STARTUPINFOW si = { .cb = sizeof(si) };
    si.dwFlags = STARTF_USESTDHANDLES;
    si.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    si.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
    si.hStdError = GetStdHandle(STD_ERROR_HANDLE);
    PROCESS_INFORMATION pi = {0};
    if (!CreateProcessW(path, NULL, NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi)) {
        fprintf(stderr, "FAIL: child launch (%lu)\n", (unsigned long)GetLastError());
        return 14;
    }
    DWORD wait = WaitForSingleObject(pi.hProcess, 30000);
    DWORD code = 15;
    if (wait == WAIT_OBJECT_0) GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    if (code != 0) return (int)code;
    puts("PASS: child returned successfully in the same session");
    return 0;
}
