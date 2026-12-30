// Unpacks one block of LZO1X, the compression Unreal Engine 3 uses in its packages. A small library for tools/package.py:
//   x86_64-w64-mingw32-clang++.exe -O2 -shared -static tools\lzo.cpp -o lzo.dll
// Returns how many bytes came out, or -1 when the block is damaged. Never reads or writes outside of the two buffers.
#include <cstddef>
#include <cstdint>

extern "C" __declspec(dllexport) long long lzo1x(const uint8_t *in, size_t in_size, uint8_t *out, size_t out_size) {
    const uint8_t *ip = in, *const in_end = in + in_size;
    uint8_t *op = out, *const out_end = out + out_size;
    size_t t = 0;
    int state = 0;  // how many bytes were copied as they are just before this instruction (4: many)
#define NEED(n) if (static_cast<size_t>(in_end - ip) < static_cast<size_t>(n)) return -1
#define ROOM(n) if (static_cast<size_t>(out_end - op) < static_cast<size_t>(n)) return -1
    auto more = [&](size_t base, size_t &length) {
        while (ip < in_end && *ip == 0) length += 255, ip++;
        if (ip >= in_end) return false;
        length += base + *ip++;
        return true;
    };
    NEED(1);
    if (*ip > 17) {
        t = *ip++ - 17;
        NEED(t); ROOM(t);
        for (size_t i = 0; i < t; i++) *op++ = *ip++;
        state = t < 4 ? static_cast<int>(t) : 4;
    }
    for (;;) {
        NEED(1);
        t = *ip++;
        size_t length, back;
        if (t < 16) {
            if (state == 0) {
                length = t;
                if (t == 0 && !more(15, length)) return -1;
                length += 3;
                NEED(length); ROOM(length);
                for (size_t i = 0; i < length; i++) *op++ = *ip++;
                state = 4;
                continue;
            }
            NEED(1);
            if (state == 4) back = 1 + 0x800 + (t >> 2) + (static_cast<size_t>(*ip++) << 2), length = 3;
            else back = 1 + (t >> 2) + (static_cast<size_t>(*ip++) << 2), length = 2;
        } else if (t >= 64) {
            NEED(1);
            back = 1 + ((t >> 2) & 7) + (static_cast<size_t>(*ip++) << 3);
            length = (t >> 5) + 1;
        } else if (t >= 32) {
            length = t & 31;
            if (length == 0 && !more(31, length)) return -1;
            length += 2;
            NEED(2);
            back = 1 + ((ip[0] | ip[1] << 8) >> 2);
            ip += 2;
        } else {
            back = (t & 8) << 11;
            length = t & 7;
            if (length == 0 && !more(7, length)) return -1;
            length += 2;
            NEED(2);
            back += (ip[0] | ip[1] << 8) >> 2;
            ip += 2;
            if (back == 0) return op - out;  // the end
            back += 0x4000;
        }
        if (static_cast<size_t>(op - out) < back) return -1;
        ROOM(length);
        for (size_t i = 0; i < length; i++, op++) *op = op[-static_cast<ptrdiff_t>(back)];
        state = ip[-2] & 3;
        NEED(state); ROOM(state);
        for (int i = 0; i < state; i++) *op++ = *ip++;
    }
}
