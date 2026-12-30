// Plays Steam's overlay against Rebirth's in-game layer, without Steam or DCUO.
//
// Steam gives the game the real Direct3D object first, and later a wrapper around it with a table of its own, which calls
// the real one. This does the same, loads the layer, makes a device, shows pictures and opens the F9 menu.
// Usage: overlay_check.exe path\to\ingame.dll      Exit 0: fine. A crash (0xC0000005) is the bug.
#include <windows.h>
#include <d3d9.h>
#include <cstdio>
#include <cstring>

extern "C" void *__imp_Direct3DCreate9;
using Create = IDirect3D9 *(WINAPI *)(UINT);
static Create real_create;
static int created;

// An object that passes every call on to the real one: its second field, as in Steam's.
struct Wrapper {
    void **table;
    void *real;
};

static void **pass_on(int count) {
    auto table = new void *[count];
    auto code = static_cast<unsigned char *>(VirtualAlloc(nullptr, 16 * count, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE));
    for (int n = 0; n < count; n++) {
        // mov rcx,[rcx+8]; mov rax,[rcx]; jmp [rax+n*8]
        unsigned char body[13] = {0x48, 0x8B, 0x49, 0x08, 0x48, 0x8B, 0x01, 0xFF, 0xA0};
        int at = n * 8;
        memcpy(body + 9, &at, 4);
        memcpy(code + 16 * n, body, 13);
        table[n] = code + 16 * n;
    }
    return table;
}

static HRESULT WINAPI wrapped_create_device(Wrapper *self, UINT adapter, D3DDEVTYPE type, HWND focus, DWORD flags, D3DPRESENT_PARAMETERS *settings, IDirect3DDevice9 **out) {
    HRESULT result = static_cast<IDirect3D9 *>(self->real)->CreateDevice(adapter, type, focus, flags, settings, out);
    if (SUCCEEDED(result)) {
        static void **table = pass_on(119);
        *out = reinterpret_cast<IDirect3DDevice9 *>(new Wrapper{table, *out});
    }
    return result;
}

static IDirect3D9 *WINAPI overlay_create(UINT version) {
    IDirect3D9 *real = real_create(version);
    if (++created == 1) return real;
    static void **table = pass_on(17);
    table[16] = reinterpret_cast<void *>(wrapped_create_device);
    return reinterpret_cast<IDirect3D9 *>(new Wrapper{table, real});
}

static int lit(IDirect3DDevice9 *device, int w, int h) {
    IDirect3DSurface9 *back = nullptr, *copy = nullptr;
    int count = 0;
    if (FAILED(device->GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO, &back))) return -1;
    if (SUCCEEDED(device->CreateOffscreenPlainSurface(w, h, D3DFMT_X8R8G8B8, D3DPOOL_SYSTEMMEM, &copy, nullptr)) && SUCCEEDED(device->GetRenderTargetData(back, copy))) {
        D3DLOCKED_RECT area;
        if (SUCCEEDED(copy->LockRect(&area, nullptr, D3DLOCK_READONLY))) {
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                    count += (reinterpret_cast<unsigned *>(static_cast<char *>(area.pBits) + y * area.Pitch)[x] & 0xFFFFFF) != 0;
            copy->UnlockRect();
        }
    }
    if (copy) copy->Release();
    back->Release();
    return count;
}

int main(int count, char **words) {
    if (count < 2) return 2;
    setvbuf(stdout, nullptr, _IONBF, 0);
    real_create = reinterpret_cast<Create>(__imp_Direct3DCreate9);
    DWORD old;
    VirtualProtect(&__imp_Direct3DCreate9, 8, PAGE_READWRITE, &old);
    __imp_Direct3DCreate9 = reinterpret_cast<void *>(overlay_create);
    _putenv("DCUO_MENU=127.0.0.1:9");
    if (!LoadLibraryA(words[1])) return printf("the layer can't be loaded: %lu\n", GetLastError()), 3;

    const int w = 800, h = 600;
    WNDCLASSA kind = {};
    kind.lpfnWndProc = DefWindowProcA;
    kind.lpszClassName = "overlay_check";
    RegisterClassA(&kind);
    HWND window = CreateWindowA("overlay_check", "", WS_OVERLAPPEDWINDOW, 0, 0, w, h, nullptr, nullptr, nullptr, nullptr);  // never shown

    // The game asks twice: once to look at the graphics card, once to draw.
    IDirect3D9 *first = Direct3DCreate9(D3D_SDK_VERSION);
    IDirect3D9 *second = Direct3DCreate9(D3D_SDK_VERSION);
    printf("the first is real, the second is wrapped: %d %d\n", first != nullptr, second != nullptr);
    D3DPRESENT_PARAMETERS settings = {};
    settings.BackBufferWidth = w, settings.BackBufferHeight = h, settings.BackBufferFormat = D3DFMT_X8R8G8B8;
    settings.SwapEffect = D3DSWAPEFFECT_COPY, settings.hDeviceWindow = window, settings.Windowed = TRUE;
    IDirect3DDevice9 *device = nullptr;
    HRESULT result = second->CreateDevice(0, D3DDEVTYPE_HAL, window, D3DCREATE_SOFTWARE_VERTEXPROCESSING, &settings, &device);
    printf("device through the wrapper: 0x%08lX\n", static_cast<unsigned long>(result));
    if (FAILED(result)) return 4;

    device->Clear(0, nullptr, D3DCLEAR_TARGET, 0, 1, 0);
    for (int i = 0; i < 5; i++) result = device->Present(nullptr, nullptr, nullptr, nullptr);
    int closed = lit(device, w, h);
    printf("5 pictures: 0x%08lX, lit pixels with the menu closed: %d\n", static_cast<unsigned long>(result), closed);

    SendMessageA(window, WM_KEYDOWN, VK_F9, 0);
    for (int i = 0; i < 10; i++) {
        device->Clear(0, nullptr, D3DCLEAR_TARGET, 0, 1, 0);
        result = device->Present(nullptr, nullptr, nullptr, nullptr);
    }
    int open = lit(device, w, h);
    printf("10 pictures: 0x%08lX, lit pixels with the menu open: %d\n", static_cast<unsigned long>(result), open);

    // A second device on the real object: its table is the one that was changed already.
    IDirect3DDevice9 *other = nullptr;
    result = first->CreateDevice(0, D3DDEVTYPE_HAL, window, D3DCREATE_SOFTWARE_VERTEXPROCESSING, &settings, &other);
    if (SUCCEEDED(result)) result = other->Present(nullptr, nullptr, nullptr, nullptr);
    printf("a device on the real object, and a picture: 0x%08lX\n", static_cast<unsigned long>(result));

    bool fine = closed == 0 && open > 1000 && SUCCEEDED(result);
    puts(fine ? "FINE" : "WRONG");
    ExitProcess(fine ? 0 : 1);
}
