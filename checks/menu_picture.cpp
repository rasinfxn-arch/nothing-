// Draws the F9 menu without DCUO and saves pictures of it. The window is never shown, and no mouse or key of the PC is used.
// Usage: menu_picture.exe path\to\ingame.dll 127.0.0.1:PORT OUT.bmp STEP...
//   key:N presses a key by its number, text:abc types, wait:N shows N pictures, save:NAME writes OUT-NAME.bmp
#include <windows.h>
#include <d3d9.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

static const int W = 1280, H = 860;
static IDirect3DDevice9 *device;

static void pictures(int n) {
    for (int i = 0; i < n; i++) {
        device->Clear(0, nullptr, D3DCLEAR_TARGET, 0xFF203040, 1, 0);
        device->Present(nullptr, nullptr, nullptr, nullptr);
        Sleep(8);
    }
}

static bool save(const std::string &name) {
    IDirect3DSurface9 *back = nullptr, *copy = nullptr;
    bool done = false;
    if (FAILED(device->GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO, &back))) return false;
    if (SUCCEEDED(device->CreateOffscreenPlainSurface(W, H, D3DFMT_X8R8G8B8, D3DPOOL_SYSTEMMEM, &copy, nullptr)) && SUCCEEDED(device->GetRenderTargetData(back, copy))) {
        D3DLOCKED_RECT area;
        if (SUCCEEDED(copy->LockRect(&area, nullptr, D3DLOCK_READONLY))) {
            BITMAPFILEHEADER head = {0x4D42, static_cast<DWORD>(54 + W * H * 4), 0, 0, 54};
            BITMAPINFOHEADER info = {40, W, -H, 1, 32, BI_RGB, 0, 0, 0, 0, 0};
            if (FILE *file = fopen(name.c_str(), "wb")) {
                fwrite(&head, 14, 1, file), fwrite(&info, 40, 1, file);
                for (int y = 0; y < H; y++) fwrite(static_cast<char *>(area.pBits) + y * area.Pitch, 4, W, file);
                fclose(file), done = true;
            }
            copy->UnlockRect();
        }
    }
    if (copy) copy->Release();
    back->Release();
    return done;
}

int main(int count, char **words) {
    if (count < 4) return 2;
    setvbuf(stdout, nullptr, _IONBF, 0);
    _putenv((std::string("DCUO_MENU=") + words[2]).c_str());
    if (!LoadLibraryA(words[1])) return printf("the layer can't be loaded: %lu\n", GetLastError()), 3;
    WNDCLASSA kind = {};
    kind.lpfnWndProc = DefWindowProcA, kind.lpszClassName = "menu_picture";
    RegisterClassA(&kind);
    HWND window = CreateWindowA("menu_picture", "", WS_OVERLAPPEDWINDOW, 0, 0, W, H, nullptr, nullptr, nullptr, nullptr);
    IDirect3D9 *direct = Direct3DCreate9(D3D_SDK_VERSION);
    D3DPRESENT_PARAMETERS settings = {};
    settings.BackBufferWidth = W, settings.BackBufferHeight = H, settings.BackBufferFormat = D3DFMT_X8R8G8B8;
    settings.SwapEffect = D3DSWAPEFFECT_COPY, settings.hDeviceWindow = window, settings.Windowed = TRUE;
    if (FAILED(direct->CreateDevice(0, D3DDEVTYPE_HAL, window, D3DCREATE_SOFTWARE_VERTEXPROCESSING, &settings, &device))) return 4;
    pictures(3);
    SendMessageA(window, WM_KEYDOWN, VK_F9, 0);
    pictures(100);
    std::string out = std::string(words[3]).substr(0, strlen(words[3]) - 4);
    for (int n = 4; n < count; n++) {
        std::string step = words[n], what = step.substr(0, step.find(':')), rest = step.substr(step.find(':') + 1);
        if (what == "key") SendMessageA(window, WM_KEYDOWN, atoi(rest.c_str()), 0), pictures(3);
        if (what == "text") for (char letter : rest) SendMessageA(window, WM_CHAR, static_cast<unsigned char>(letter), 0), pictures(1);
        if (what == "wait") pictures(atoi(rest.c_str()));
        if (what == "save") printf("%s: %s\n", rest.c_str(), save(out + "-" + rest + ".bmp") ? "saved" : "NOT saved");
    }
    ExitProcess(0);
}
