// Used only by the interactive smoke test. Require genuine WM_POINTER
// messages from the desktop, never an out-of-context API failure.
static FILE *events;
static int moved, clicks, pressed, dragged;
static POINT start;
static LRESULT CALLBACK window_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_TIMER) {
        fprintf(events, "FAIL: timed out waiting for input\n");
        PostQuitMessage(30);
        return 0;
    }
    if (msg == WM_POINTERDOWN || msg == WM_POINTERUP || msg == WM_POINTERUPDATE) {
        POINTER_INFO info;
        UINT32 id = GET_POINTERID_WPARAM(wp);
        if (!GetPointerInfo(id, &info) || info.pointerId != id || info.pointerType != PT_MOUSE) {
            fprintf(events, "FAIL: pointer message %u, id %u, error %lu\n", msg, id,
                    GetLastError());
            PostQuitMessage(31);
            return 0;
        }
        POINT p = info.ptPixelLocation;
        fprintf(events, "pointer %u %ld,%ld flags %x change %d\n", msg, p.x, p.y, info.pointerFlags,
                info.ButtonChangeType);
        if (msg == WM_POINTERDOWN) {
            if (info.ButtonChangeType != POINTER_CHANGE_FIRSTBUTTON_DOWN ||
                !(info.pointerFlags & POINTER_FLAG_FIRSTBUTTON)) {
                fprintf(events, "FAIL: button down state\n");
                PostQuitMessage(32);
                return 0;
            }
            start = p;
            pressed = 1;
            SetCapture(hwnd);
        } else if (msg == WM_POINTERUP) {
            if (!pressed || info.ButtonChangeType != POINTER_CHANGE_FIRSTBUTTON_UP ||
                (info.pointerFlags & POINTER_FLAG_FIRSTBUTTON)) {
                fprintf(events, "FAIL: button up state\n");
                PostQuitMessage(33);
                return 0;
            }
            pressed = 0;
            ReleaseCapture();
            if (abs(p.x - start.x) < 5 && abs(p.y - start.y) < 5)
                ++clicks;
            if (moved && clicks && dragged) {
                fprintf(events, "PASS: pointer motion, click and drag\n");
                PostQuitMessage(0);
            }
        } else if (!pressed) {
            moved = 1;
        } else if ((info.pointerFlags & POINTER_FLAG_FIRSTBUTTON) && abs(p.x - start.x) > 30) {
            dragged = 1;
        }
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static int pointer_events(FILE *report) {
    events = report;
    // UMU may create a console over the probe. Reports go to files.
    FreeConsole();
    if (!EnableMouseInPointer(TRUE) && !IsMouseInPointerEnabled())
        return 34;
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = window_proc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.lpszClassName = L"TuxedoPointerTest";
    wc.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
    if (!RegisterClassW(&wc))
        return 35;
    HWND hwnd =
        CreateWindowExW(WS_EX_TOPMOST, wc.lpszClassName, L"Tuxedo pointer test",
                        WS_POPUP | WS_VISIBLE, 100, 100, 640, 420, NULL, NULL, wc.hInstance, NULL);
    if (!hwnd || !SetTimer(hwnd, 1, 25000, NULL))
        return 36;
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    POINT origin = {0, 0};
    ClientToScreen(hwnd, &origin);
    fprintf(report, "READY %ld %ld\n", origin.x, origin.y);
    MSG msg = {0};
    while (GetMessageW(&msg, NULL, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    DestroyWindow(hwnd);
    return (int)msg.wParam;
}
