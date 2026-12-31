# Launcher and Proton

The wrapper starts the installed GUI and keeps it responsible for its Windows behavior. No launcher artwork, account data, program code or game files are distributed with the wrapper.

* main.main at 0x1408d86c0 selects the normal UI without arguments. The diagnostic smoke switch exits after a frame, so it cannot test input. main.launcherMutex at 0x1408d8b80 limits the GUI to one instance. The wrapper also locks its own session during setup and play.
* main.(*launcherUI).loop at 0x1408d9da0 sets size to 920 × 640 dp (float bits 44660000, 44200000) and minimum to 640 × 580 dp (44200000, 44110000). This loop drives events and refreshes server state. These dimensions in mechanics.json describe the Windows GUI. Tuxedo opens its own compact 600 × 388 dp window.
* readyToPlay at 0x1408dcb20 and playGame at 0x1408dcc60 gate Play on sign-in and read settings (0x1408da9a0). launcherGameArgs at 0x1408d8260 handles Overwatch.exe. The pack README identifies version 1.74.0.0.104319. JOIN.txt requires the adjacent data folder. A path hint converts Linux / to Windows backslashes under Z:. It does not select the game on the user's behalf.
* playGame.func1 at 0x1408f46e0 saves settings and starts runJoinWithContent at 0x1408bc680, which invokes waitForGame at 0x1408de6c0. Do not run a separate game process from Linux. Only the Windows launcher should hold credentials and manage the connection.
* Gio windowProc at 0x140886b40 takes the low 16 bits of wParam (mask 65535) for messages 0x245, 0x246, 0x247 and 0x24c. GetPointerInfo at 0x1407438c0 treats zero as failure. The error branch returns to 0x1408889b5 after a panic call. The offline trace shows message 0x245, ID 1, invalid parameter. Button changes 1 through 10 form five pairs, odd for down, even for up. Cursor selection (0x140891560, 0x14088b9a0, 0x14088ba40) and D3D11 presentation (0x1408849e0) are separate. Changing the renderer did not resolve this failure.

## Local compatibility behavior

On the four [tested Proton builds](docs/RUNTIME.md), the x64 Wine user32 GetPointerInfo stub returns FALSE with error 87. Tuxedo resolves the named export in the PE image and redirects it in a private copy to a locally built mouse helper. Known native pointer support bypasses this step. Unknown implementations stop before prefix preparation.

The launcher helper reads current mouse position and button state because Wine can deliver a pointer event before updating queued mouse state. It uses the message position as a fallback and retains message time. For zero-based button i the change is 2i + 1 on press and 2i + 2 on release. Other executables retain the original stub behavior. This covers mouse input only.

The launcher runs with waitforexitandrun inside a dedicated environment. UMU prepares the prefix first. Tuxedo never patches the Steam installation or the Windows launcher.
