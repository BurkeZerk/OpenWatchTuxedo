// Mouse-only implementation for the launcher's Gio event loop on recognized Wine stubs.
#define _WIN32_WINNT 0x0a00
#include <windows.h>

static _Thread_local unsigned last_buttons;
static _Thread_local UINT32 frame;
static BOOL is_launcher;

BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID reserved) {
    (void)module;
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) {
        WCHAR path[32768];
        DWORD len = GetModuleFileNameW(NULL, path, 32768);
        if (len && len < 32768) {
            const WCHAR *name = wcsrchr(path,L'\\');
            is_launcher = !_wcsicmp(name ? name + 1 : path, L"OpenWatchLauncher.exe");
        }
    }
    return TRUE;
}

__declspec(dllexport) BOOL WINAPI MouseInfo(UINT32 id, POINTER_INFO *info) {
    // Preserve this Proton version's original result for other applications.
    if (!is_launcher || !info) {
        SetLastError(ERROR_INVALID_PARAMETER);
        return FALSE;
    }
    ZeroMemory(info,sizeof(*info));
    // Wine dispatches WM_POINTER before updating the thread's queued
    // mouse message. GetMessagePos and GetKeyState can lag by one event.
    if (!GetCursorPos(&info->ptPixelLocation)) {
        DWORD pos = GetMessagePos();
        info->ptPixelLocation.x = (SHORT)LOWORD(pos);
        info->ptPixelLocation.y = (SHORT)HIWORD(pos);
    }
    info->ptPixelLocationRaw = info->ptPixelLocation;
    info->pointerType = PT_MOUSE;
    info->pointerId = id;
    info->frameId = ++frame;
    info->historyCount = 1;
    info->dwTime = GetMessageTime();
    info->hwndTarget = GetCapture();
    if (!info->hwndTarget) info->hwndTarget = WindowFromPoint(info->ptPixelLocation);
    info->pointerFlags = POINTER_FLAG_PRIMARY | POINTER_FLAG_INRANGE | POINTER_FLAG_CONFIDENCE;
    const int keys[] = { VK_LBUTTON,VK_RBUTTON,VK_MBUTTON,VK_XBUTTON1,VK_XBUTTON2 };
    unsigned buttons = 0;
    for (unsigned i = 0; i < 5; ++i) {
        if (GetAsyncKeyState(keys[i]) & 0x8000) {
            buttons |= 1u << i;
            info->pointerFlags |= POINTER_FLAG_FIRSTBUTTON << i;
        }
    }
    if (buttons) info->pointerFlags |= POINTER_FLAG_INCONTACT;
    if (buttons == last_buttons) info->pointerFlags |= POINTER_FLAG_UPDATE;
    else {
        unsigned i = 0;
        while (!((buttons ^ last_buttons) & (1u << i))) ++i;
        BOOL down = !!(buttons & (1u << i));
        info->ButtonChangeType = POINTER_CHANGE_FIRSTBUTTON_DOWN + 2*i + !down;
        info->pointerFlags |= down ? POINTER_FLAG_DOWN : POINTER_FLAG_UP;
        last_buttons = buttons;
    }
    return TRUE;
}
