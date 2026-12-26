/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
#include "../../../vendor/PVRTDecompress/PVRTDecompress.cpp"
extern "C" {
uint32_t touchHLE_decompress_pvrtc(const void *pvrtc_data, bool is_2bit,
                                   uint32_t width, uint32_t height,
                                   uint8_t *rgba_data) {
  return pvr::PVRTDecompressPVRTC(pvrtc_data, is_2bit, width, height,
                                  rgba_data);
}
}

#if defined(_WIN32) && (defined(_M_X64) || defined(__x86_64__))
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <cstring>

namespace {
// The vendor codec reads each block and its neighbours. mapDecompressedData
// owns the bottom half of one word row and the top half of the next, even
// across the wrap. No two jobs ever write the same output pixel.
struct PvrtcRows {
  const uint8_t *src;
  pvr::Pixel32 *dst;
  uint32_t width, nx, ny;
  uint8_t bpp;
  volatile LONG next;
  uint32_t xoff[1024];

  pvr::PVRTCWord read(uint32_t x, uint32_t yoff) const {
    pvr::PVRTCWord word;
    static_assert(sizeof(word) == 8, "PVRTC block size");
    // Morton X and Y bits are disjoint, including rectangular textures.
    std::memcpy(&word, src + ((xoff[x] | yoff) * 8), sizeof(word));
    return word;
  }

  void run() {
    pvr::Pixel32 pixels[32];
    for (;;) {
      const uint32_t start = InterlockedExchangeAdd(&next, 4);
      if (start >= ny) return;
      for (uint32_t y = start; y < start + 4; ++y) {
        const int top = (y + ny - 1) & (ny - 1);
        const int bottom = y;
        const uint32_t a = pvr::TwiddleUV(nx, ny, 0, top);
        const uint32_t b = pvr::TwiddleUV(nx, ny, 0, bottom);
        int left = nx - 1;
        auto p = read(left, a);
        auto r = read(left, b);
        for (int x = 0; x < static_cast<int>(nx); ++x) {
          const auto q = read(x, a);
          const auto s = read(x, b);
          const pvr::PVRTCWordIndices at = {
              {left, top}, {x, top}, {left, bottom}, {x, bottom}};
          pvr::pvrtcGetDecompressedPixels(p, q, r, s, pixels, bpp);
          pvr::mapDecompressedData(dst, width, pixels, at, bpp);
          p = q;
          r = s;
          left = x;
        }
      }
    }
  }
};

void CALLBACK decodeRows(PTP_CALLBACK_INSTANCE, void *context, PTP_WORK) {
  static_cast<PvrtcRows *>(context)->run();
}
} // namespace

extern "C" uint32_t touchHLE_decompress_pvrtc_rows(
    const void *data, bool twoBpp, uint32_t w, uint32_t h, uint8_t *dst) {
  // Tiny mip levels and unusual inputs keep the vendor's padding semantics.
  if (w > 4096 || h > 4096 || w < 32 || h < 32 || (w & (w - 1)) ||
      (h & (h - 1)) || w * h < 16384)
    return touchHLE_decompress_pvrtc(data, twoBpp, w, h, dst);

  PvrtcRows rows;
  rows.src = static_cast<const uint8_t *>(data);
  rows.dst = reinterpret_cast<pvr::Pixel32 *>(dst);
  rows.width = w;
  rows.nx = w / (twoBpp ? 8 : 4);
  rows.ny = h / 4;
  rows.bpp = twoBpp ? 2 : 4;
  rows.next = 0;
  for (uint32_t x = 0; x < rows.nx; ++x)
    rows.xoff[x] = pvr::TwiddleUV(rows.nx, rows.ny, x, 0);

  // At most two pool workers plus the caller. Everything joins before the
  // guest memory borrow ends. Neither GL nor guest state enters the pool.
  PTP_WORK work = CreateThreadpoolWork(decodeRows, &rows, nullptr);
  if (work) {
    SubmitThreadpoolWork(work);
    if (w * h >= 65536) SubmitThreadpoolWork(work);
  }
  rows.run();
  if (work) {
    WaitForThreadpoolWorkCallbacks(work, FALSE);
    CloseThreadpoolWork(work);
  }
  return w * h / (twoBpp ? 4 : 2);
}
#endif
