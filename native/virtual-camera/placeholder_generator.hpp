// CamWisp virtual camera standby and diagnostic patterns.
#pragma once

#include <cstdint>
#include <cmath>
#include <cstring>
#include <vector>
#include <algorithm>

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
extern "C" IMAGE_DOS_HEADER __ImageBase;

namespace phonecam::vcam {

struct YuvColor {
  uint8_t y;
  uint8_t u;
  uint8_t v;
};

// Standard Rec.601 color bar values
inline constexpr YuvColor kColorWhite   = {235, 128, 128};
inline constexpr YuvColor kColorYellow  = {210,  16, 146};
inline constexpr YuvColor kColorCyan    = {170, 166,  16};
inline constexpr YuvColor kColorGreen   = {145,  54,  34};
inline constexpr YuvColor kColorMagenta = {106, 202, 222};
inline constexpr YuvColor kColorRed     = { 81,  90, 240};
inline constexpr YuvColor kColorBlue    = { 41, 240, 110};
inline constexpr YuvColor kColorBlack   = { 16, 128, 128};

/**
 * Fills an NV12 buffer with SMPTE-style 8-color test bars.
 * Width and height must be even numbers.
 */
inline void GenerateColorBarsNV12(uint32_t width, uint32_t height, std::vector<uint8_t>* out) {
  const size_t ySize = static_cast<size_t>(width) * height;
  const size_t uvSize = ySize / 2;
  out->resize(ySize + uvSize);

  uint8_t* yPlane = out->data();
  uint8_t* uvPlane = out->data() + ySize;

  const YuvColor bars[8] = {
      kColorWhite, kColorYellow, kColorCyan, kColorGreen,
      kColorMagenta, kColorRed, kColorBlue, kColorBlack
  };

  const uint32_t barWidth = std::max<uint32_t>(1, width / 8);

  for (uint32_t r = 0; r < height; ++r) {
    uint8_t* rowY = yPlane + static_cast<size_t>(r) * width;
    for (uint32_t c = 0; c < width; ++c) {
      uint32_t barIdx = std::min<uint32_t>(c / barWidth, 7);
      rowY[c] = bars[barIdx].y;
    }
  }

  const uint32_t uvHeight = height / 2;
  const uint32_t uvWidth = width / 2;
  for (uint32_t r = 0; r < uvHeight; ++r) {
    uint8_t* rowUv = uvPlane + static_cast<size_t>(r) * width;
    for (uint32_t c = 0; c < uvWidth; ++c) {
      uint32_t barIdx = std::min<uint32_t>((c * 2) / barWidth, 7);
      rowUv[c * 2 + 0] = bars[barIdx].u;
      rowUv[c * 2 + 1] = bars[barIdx].v;
    }
  }
}

// The artwork and reflected caption are baked into both drivers. Only
// scale on format changes. Never load files from a video consumer's cwd.
inline const uint8_t* StandbyAsset() {
  const auto module = reinterpret_cast<HMODULE>(&__ImageBase);
  auto resource = FindResourceW(module, MAKEINTRESOURCEW(181), MAKEINTRESOURCEW(10));
  if (!resource || SizeofResource(module, resource) != 1280 * 720 * 3 / 2) return nullptr;
  return static_cast<const uint8_t*>(LockResource(LoadResource(module, resource)));
}

inline void GenerateDisconnectedNV12(uint32_t width, uint32_t height, std::vector<uint8_t>* out) {
  if (!out) return;
  if (!width || !height || ((width | height) & 1u) || width > 8192 || height > 8192) {
    out->clear();
    return;
  }
  const size_t size = static_cast<size_t>(width) * height;
  out->resize(size + size / 2);
  std::fill_n(out->data(), size, uint8_t{16});
  std::fill_n(out->data() + size, size / 2, uint8_t{128});
  const auto* src = StandbyAsset();
  if (!src) return;
  // Fit without distorting the lens or clipping either caption. Keep all
  // chroma samples on even coordinates when pillarboxing or letterboxing.
  const unsigned w = (std::min)(width, height * 16 / 9) & ~1u;
  const unsigned h = (std::min)(height, width * 9 / 16) & ~1u;
  if (!w || !h) return;
  const unsigned left = ((width - w) / 2) & ~1u;
  const unsigned top = ((height - h) / 2) & ~1u;
  for (unsigned y = 0; y < h; ++y) {
    auto* dst = out->data() + (top + y) * width + left;
    const auto* row = src + (y * 720 / h) * 1280;
    for (unsigned x = 0; x < w; ++x) dst[x] = row[x * 1280 / w];
    if (y & 1u) continue;
    auto* uv = out->data() + size + (top + y) / 2 * width + left;
    const auto* chroma = src + 1280 * 720 + (y * 360 / h) * 1280;
    for (unsigned x = 0; x < w; x += 2) {
      const auto pos = (x * 1280 / w) & ~1u;
      uv[x] = chroma[pos];
      uv[x + 1] = chroma[pos + 1];
    }
  }
}

}  // namespace phonecam::vcam
