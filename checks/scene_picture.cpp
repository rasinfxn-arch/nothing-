// Draws a small city the way the game's engine draws one, with Rebirth's in-game layer loaded, and saves pictures of it.
// Nothing of DCUO is used, the window is never shown, and no mouse or key of the PC is touched.
//
// The order is the engine's: the scene goes into a picture of its own, a little larger than the screen, with a depth buffer;
// the depth is wiped and something is drawn in front; the finished picture goes onto the screen; bars and texts go on top.
// Usage: scene_picture.exe path\to\ingame.dll OUT.bmp [pictures] [w h]      Settings: graphics.json in the folder DCUO_GRAPHICS
#include <windows.h>
#include <d3d9.h>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

static int W = 1920, H = 1080;
static IDirect3DDevice9 *device;
static IDirect3DTexture9 *scene, *street, *windows, *plain;
static IDirect3DSurface9 *scene_surface, *depth, *second;
// Another order, which DCUO has too: nothing in front, and an empty depth buffer in use while the texts are drawn.
static const bool OTHER = getenv("SCENE_SECOND_DEPTH") != nullptr;
static HWND window;
static D3DPRESENT_PARAMETERS settings;

struct Point { float x, y, z; DWORD colour; float u, v; };
struct Flat { float x, y, z, w; DWORD colour; float u, v; };
static const DWORD POINT_KIND = D3DFVF_XYZ | D3DFVF_DIFFUSE | D3DFVF_TEX1, FLAT_KIND = D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1;

static DWORD shade(DWORD c, float by) {
    auto part = [&](int at) { float v = ((c >> at) & 255) * by; return DWORD(v > 255 ? 255 : v) << at; };
    return 0xFF000000 | part(0) | part(8) | part(16);
}

static IDirect3DTexture9 *made(int size, DWORD (*colour)(int, int, int)) {
    IDirect3DTexture9 *texture = nullptr;
    device->CreateTexture(size, size, 0, D3DUSAGE_AUTOGENMIPMAP, D3DFMT_A8R8G8B8, D3DPOOL_MANAGED, &texture, nullptr);
    D3DLOCKED_RECT area;
    texture->LockRect(0, &area, nullptr, 0);
    for (int y = 0; y < size; y++)
        for (int x = 0; x < size; x++) reinterpret_cast<DWORD *>(static_cast<char *>(area.pBits) + y * area.Pitch)[x] = colour(x, y, size);
    texture->UnlockRect(0);
    texture->GenerateMipSubLevels();
    return texture;
}

static bool targets() {
    // As the engine does it: rounded up, so the scene only fills a part of it.
    int w = W + 8, h = H + 16;
    IDirect3DTexture9 *t = nullptr;
    if (FAILED(device->CreateTexture(w, h, 1, D3DUSAGE_RENDERTARGET, D3DFMT_A16B16G16R16F, D3DPOOL_DEFAULT, &t, nullptr))) return false;
    scene = t;
    scene->GetSurfaceLevel(0, &scene_surface);
    if (FAILED(device->CreateDepthStencilSurface(W, H, D3DFMT_D24S8, D3DMULTISAMPLE_NONE, 0, TRUE, &second, nullptr))) return false;
    return SUCCEEDED(device->CreateDepthStencilSurface(w, h, D3DFMT_D24S8, D3DMULTISAMPLE_NONE, 0, TRUE, &depth, nullptr));
}

static void drop() {
    scene_surface->Release(), scene->Release(), second->Release();
    printf("holders of the depth buffer after the game let go: %lu\n", depth->Release());
}

static int drawn;

static void box(float x, float y, float z, float w, float d, float h, DWORD c, IDirect3DTexture9 *texture, float tile) {
    float a = x - w / 2, b = x + w / 2, e = y - d / 2, f = y + d / 2, g = z, i = z + h;
    struct Side { float p[4][3]; float light, u, v; } sides[5] = {
        {{{a, e, g}, {b, e, g}, {b, e, i}, {a, e, i}}, 0.62f, w, h}, {{{b, e, g}, {b, f, g}, {b, f, i}, {b, e, i}}, 0.85f, d, h}, {{{a, f, g}, {a, e, g}, {a, e, i}, {a, f, i}}, 0.45f, d, h},
        {{{b, f, g}, {a, f, g}, {a, f, i}, {b, f, i}}, 0.4f, w, h}, {{{a, e, i}, {b, e, i}, {b, f, i}, {a, f, i}}, 1.0f, w, d}};
    std::vector<Point> all;
    for (auto &s : sides) {
        DWORD colour = shade(c, s.light);
        Point q[4];
        for (int n = 0; n < 4; n++) q[n] = {s.p[n][0], s.p[n][1], s.p[n][2], colour, (n == 1 || n == 2) ? s.u / tile : 0, n >= 2 ? 0 : s.v / tile};
        for (int n : {0, 1, 2, 0, 2, 3}) all.push_back(q[n]);
    }
    device->SetTexture(0, texture);
    device->DrawPrimitiveUP(D3DPT_TRIANGLELIST, UINT(all.size() / 3), all.data(), sizeof(Point));
    drawn++;
}

static void ball(float x, float y, float z, float r, DWORD c) {
    std::vector<Point> all;
    const int N = 14;
    auto at = [&](int i, int j) {
        float t = 3.14159f * i / N, p = 6.28318f * j / N, nx = sinf(t) * cosf(p), ny = sinf(t) * sinf(p), nz = cosf(t);
        float light = 0.45f + 0.55f * fmaxf(0, nx * 0.5f - ny * 0.4f + nz * 0.75f);
        return Point{x + nx * r, y + ny * r, z + nz * r, shade(c, light), 0, 0};
    };
    for (int i = 0; i < N; i++)
        for (int j = 0; j < N; j++) for (Point q : {at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i, j + 1)}) all.push_back(q);
    device->SetTexture(0, plain);
    device->DrawPrimitiveUP(D3DPT_TRIANGLELIST, UINT(all.size() / 3), all.data(), sizeof(Point));
    drawn++;
}

static void someone(float x, float y, DWORD suit, DWORD cape) {
    box(x - 14, y, 0, 18, 20, 90, shade(suit, 0.8f), plain, 100), box(x + 14, y, 0, 18, 20, 90, shade(suit, 0.8f), plain, 100);
    box(x, y, 90, 56, 28, 70, suit, plain, 100), box(x - 38, y, 80, 16, 18, 75, suit, plain, 100), box(x + 38, y, 80, 16, 18, 75, suit, plain, 100);
    box(x, y + 20, 30, 62, 6, 128, cape, plain, 100);
    ball(x, y, 180, 17, 0xFFE0B090);
    box(x, y - 16, 120, 20, 4, 20, 0xFFFFE030, plain, 100);
}

static void flat(float x, float y, float w, float h, DWORD c) {
    Flat q[4] = {{x, y, 0, 1, c, 0, 0}, {x + w, y, 0, 1, c, 1, 0}, {x, y + h, 0, 1, c, 0, 1}, {x + w, y + h, 0, 1, c, 1, 1}};
    device->DrawPrimitiveUP(D3DPT_TRIANGLESTRIP, 2, q, sizeof(Flat));
}

static void sampling(DWORD least, DWORD mip, DWORD angle) {
    device->SetSamplerState(0, D3DSAMP_MINFILTER, least), device->SetSamplerState(0, D3DSAMP_MAGFILTER, D3DTEXF_LINEAR);
    device->SetSamplerState(0, D3DSAMP_MIPFILTER, mip), device->SetSamplerState(0, D3DSAMP_MAXANISOTROPY, angle), device->SetSamplerState(0, D3DSAMP_MIPMAPLODBIAS, 0);
}

static HRESULT picture() {
    IDirect3DSurface9 *back = nullptr;
    device->GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO, &back);
    device->BeginScene();
    device->SetRenderTarget(0, scene_surface), device->SetDepthStencilSurface(depth);
    D3DVIEWPORT9 view = {0, 0, DWORD(W), DWORD(H), 0, 1};
    device->SetViewport(&view);
    device->Clear(0, nullptr, D3DCLEAR_TARGET | D3DCLEAR_ZBUFFER | D3DCLEAR_STENCIL, 0xFF6FA8DC, 1, 0);
    // The engine's way of depth: nearest 10 units, no farthest.
    const float share = 0.001f, nearest = 10;
    D3DMATRIX lens = {}, eye = {};
    lens._11 = 1, lens._22 = float(W) / H, lens._33 = 1 - share, lens._34 = 1, lens._43 = -nearest * (1 - share);
    // It looks along y, from a little above, and up is z.
    float tilt = 0.12f, c = cosf(tilt), s = sinf(tilt), ex = 60, ey = -430, ez = 235;
    float right[3] = {1, 0, 0}, up[3] = {0, s, c}, ahead[3] = {0, c, -s};
    for (int n = 0; n < 3; n++) eye.m[n][0] = right[n], eye.m[n][1] = up[n], eye.m[n][2] = ahead[n];
    eye._41 = -(ex * right[0] + ey * right[1] + ez * right[2]), eye._42 = -(ex * up[0] + ey * up[1] + ez * up[2]), eye._43 = -(ex * ahead[0] + ey * ahead[1] + ez * ahead[2]), eye._44 = 1;
    D3DMATRIX one = {};
    one._11 = one._22 = one._33 = one._44 = 1;
    device->SetTransform(D3DTS_PROJECTION, &lens), device->SetTransform(D3DTS_VIEW, &eye), device->SetTransform(D3DTS_WORLD, &one);
    // The numbers the engine gives its shaders: the world with the camera in its middle becomes the picture.
    float whole[16] = {}, moved[4] = {-ex, -ey, -ez, 1};
    for (int row = 0; row < 3; row++)
        for (int col = 0; col < 4; col++) whole[row * 4 + col] = eye.m[row][0] * lens.m[0][col] + eye.m[row][1] * lens.m[1][col] + eye.m[row][2] * lens.m[2][col];
    for (int col = 0; col < 4; col++) whole[12 + col] = lens.m[3][col];
    device->SetVertexShaderConstantF(0, whole, 4), device->SetVertexShaderConstantF(5, moved, 1);
    device->SetFVF(POINT_KIND);
    device->SetRenderState(D3DRS_ZENABLE, TRUE), device->SetRenderState(D3DRS_ZWRITEENABLE, TRUE), device->SetRenderState(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);
    device->SetRenderState(D3DRS_LIGHTING, FALSE), device->SetRenderState(D3DRS_CULLMODE, D3DCULL_NONE), device->SetRenderState(D3DRS_ALPHABLENDENABLE, FALSE);
    sampling(D3DTEXF_ANISOTROPIC, D3DTEXF_POINT, 4);
    drawn = 0;
    box(0, 4000, -20, 9000, 12000, 20, 0xFF9A9A9A, street, 400);
    for (int row = 0; row < 9; row++)
        for (int side = -1; side <= 1; side += 2) {
            DWORD walls[] = {0xFFB07858, 0xFF8898A8, 0xFFC0B090, 0xFF708068};
            box(side * 760.f, 700.f + row * 900, 0, 620, 700, 900.f + (row * 7 + side * 3) % 5 * 260, walls[(row * 3 + side + 1) & 3], windows, 300);
            box(side * 400.f, 700.f + row * 900, 0, 90, 700, 12, 0xFFB8B8B0, plain, 100);
            box(side * 380.f, 420.f + row * 900, 0, 10, 10, 330, 0xFF404048, plain, 100);
            ball(side * 380.f, 420.f + row * 900, 340, 24, 0xFFFFF4C0);
        }
    for (int n = 0; n < 12; n++) box(-250.f + n % 4 * 60, 150.f + n / 4 * 60, n / 4 * 0.f, 55, 55, 55.f + n % 3 * 30, n % 2 ? 0xFFA06030 : 0xFF806040, plain, 100);
    box(260, 260, 0, 200, 90, 70, 0xFFD02828, plain, 100), box(260, 270, 70, 120, 84, 46, 0xFF203040, plain, 100);
    for (int n = 0; n < 4; n++) ball(180.f + n % 2 * 160, 214.f + n / 2 * 92, 20, 21, 0xFF181818);
    someone(0, 0, 0xFF2850C8, 0xFFC82020), someone(130, 90, 0xFF303038, 0xFF181820), someone(-120, 330, 0xFF20A050, 0xFF106030);
    ball(48, -10, 122, 13, 0xFF60FFFF);
    // Something the engine draws in front of everything, with a depth of its own.
    if (!OTHER) device->Clear(0, nullptr, D3DCLEAR_ZBUFFER, 0, 1, 0);
    if (!OTHER) box(330, -120, 60, 30, 30, 30, 0xFFE0E040, plain, 100);
    // The finished scene goes onto the screen, then what belongs on top.
    device->SetRenderTarget(0, back), device->SetDepthStencilSurface(OTHER ? second : nullptr);
    device->SetFVF(FLAT_KIND);
    device->SetRenderState(D3DRS_ZENABLE, FALSE);
    device->SetTexture(0, scene);
    sampling(D3DTEXF_POINT, D3DTEXF_NONE, 1);
    float u = float(W) / (W + 8), v = float(H) / (H + 16);
    Flat all[4] = {{-0.5f, -0.5f, 0, 1, ~0u, 0, 0}, {W - 0.5f, -0.5f, 0, 1, ~0u, u, 0}, {-0.5f, H - 0.5f, 0, 1, ~0u, 0, v}, {W - 0.5f, H - 0.5f, 0, 1, ~0u, u, v}};
    device->DrawPrimitiveUP(D3DPT_TRIANGLESTRIP, 2, all, sizeof(Flat));
    device->SetTexture(0, plain);
    device->SetRenderState(D3DRS_ALPHABLENDENABLE, TRUE), device->SetRenderState(D3DRS_SRCBLEND, D3DBLEND_SRCALPHA), device->SetRenderState(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA);
    flat(40, 40, 420, 90, 0xB0081828), flat(120, 56, 320, 22, 0xFF40C040), flat(120, 86, 240, 16, 0xFF3080F0);
    for (int n = 0; n < 8; n++) flat(W / 2 - 330.f + n * 84, H - 110.f, 72, 72, 0xC0102040), flat(W / 2 - 322.f + n * 84, H - 102.f, 56, 56, n % 2 ? 0xFFF08020 : 0xFF20B0F0);
    device->EndScene();
    back->Release();
    return device->Present(nullptr, nullptr, nullptr, nullptr);
}

static bool save(const std::string &name) {
    // What was shown last is still there: the pictures are copied to the screen, not swapped.
    IDirect3DSurface9 *back = nullptr, *copy = nullptr;
    bool done = false;
    if (FAILED(device->GetBackBuffer(0, 0, D3DBACKBUFFER_TYPE_MONO, &back))) return false;
    if (SUCCEEDED(device->CreateOffscreenPlainSurface(W, H, D3DFMT_A8R8G8B8, D3DPOOL_SYSTEMMEM, &copy, nullptr)) && SUCCEEDED(device->GetRenderTargetData(back, copy))) {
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
    if (count < 3) return 2;
    setvbuf(stdout, nullptr, _IONBF, 0);
    int pictures = count > 3 ? atoi(words[3]) : 200;
    if (count > 5) W = atoi(words[4]), H = atoi(words[5]);
    _putenv("DCUO_MENU=127.0.0.1:9");
    if (!LoadLibraryA(words[1])) return printf("the layer can't be loaded: %lu\n", GetLastError()), 3;
    WNDCLASSA kind = {};
    kind.lpfnWndProc = DefWindowProcA, kind.lpszClassName = "scene_picture";
    RegisterClassA(&kind);
    window = CreateWindowA("scene_picture", "", WS_OVERLAPPEDWINDOW, 0, 0, W, H, nullptr, nullptr, nullptr, nullptr);
    IDirect3D9 *direct = Direct3DCreate9(D3D_SDK_VERSION);
    settings.BackBufferWidth = W, settings.BackBufferHeight = H, settings.BackBufferFormat = D3DFMT_A8R8G8B8;
    settings.SwapEffect = D3DSWAPEFFECT_COPY, settings.hDeviceWindow = window, settings.Windowed = TRUE, settings.PresentationInterval = D3DPRESENT_INTERVAL_IMMEDIATE;
    HRESULT result = direct->CreateDevice(0, D3DDEVTYPE_HAL, window, D3DCREATE_HARDWARE_VERTEXPROCESSING | D3DCREATE_PUREDEVICE | D3DCREATE_FPU_PRESERVE, &settings, &device);
    if (FAILED(result)) return printf("no device: 0x%08lX\n", static_cast<unsigned long>(result)), 4;
    street = made(512, [](int x, int y, int) -> DWORD { bool line = x % 256 < 5 || y % 256 < 5; int grain = (x * 7919 ^ y * 104729) % 23; return line ? 0xFFE8E8C0 : 0xFF000000 | (120 + grain) * 0x010101; });
    windows = made(256, [](int x, int y, int) -> DWORD { bool pane = x % 64 > 14 && x % 64 < 50 && y % 64 > 10 && y % 64 < 52; return pane ? ((x / 64 * 5 + y / 64 * 3) % 4 == 0 ? 0xFFFFF0B0 : 0xFF405870) : 0xFFE0E0E0; });
    plain = made(4, [](int, int, int) -> DWORD { return ~0u; });
    if (!targets()) return printf("no pictures to draw in\n"), 5;
    int bad = 0;
    LARGE_INTEGER rate, from, to;
    QueryPerformanceFrequency(&rate), QueryPerformanceCounter(&from);
    for (int n = 0; n < pictures; n++) {
        MSG message;
        while (PeekMessageA(&message, nullptr, 0, 0, PM_REMOVE)) DispatchMessageA(&message);
        bad += FAILED(picture());
    }
    QueryPerformanceCounter(&to);
    printf("%d pictures of %d things, %d went wrong, %.2f ms each\n", pictures, drawn, bad, 1000. * (to.QuadPart - from.QuadPart) / rate.QuadPart / pictures);
    printf("saved: %d\n", save(words[2]));
    // Another size of the window: everything on the card has to be let go before.
    drop();
    settings.BackBufferWidth = W = 1280, settings.BackBufferHeight = H = 720;
    result = device->Reset(&settings);
    printf("another size: 0x%08lX\n", static_cast<unsigned long>(result));
    if (FAILED(result) || !targets()) return printf("WRONG\n"), 6;
    for (int n = 0; n < 20; n++) bad += FAILED(picture());
    std::string small = words[2];
    save(small.substr(0, small.size() - 4) + "-small.bmp");
    printf(bad ? "WRONG\n" : "FINE\n");
    ExitProcess(bad ? 1 : 0);
}
