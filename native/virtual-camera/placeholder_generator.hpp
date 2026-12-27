// CamWisp virtual camera standby and diagnostic patterns.
#pragma once

#include <cstdint>
#include <cmath>
#include <cstring>
#include <vector>
#include <algorithm>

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

// The consumer can mirror video independently. Use a symmetric phone,
// paused aperture and viewfinder instead of text that can appear backwards.
// Both drivers cache this frame. No font, file or GPU access in Frame Server.
inline void GenerateDisconnectedNV12(uint32_t width, uint32_t height, std::vector<uint8_t>* out) {
  if (!out) return;
  if (!width || !height || ((width | height) & 1u) || width > 8192 || height > 8192) {
    out->clear();
    return;
  }
  const size_t size = static_cast<size_t>(width) * height;
  out->resize(size + size / 2);
  const float scale = static_cast<float>(std::min(width, height));
  const float aa = 1.0f / scale;
  auto saturate = [](float a) { return std::clamp(a, 0.0f, 1.0f); };
  auto box = [](float x, float y, float w, float h, float radius) {
    const float u = std::abs(x) - w + radius, v = std::abs(y) - h + radius;
    const float a = std::max(u, 0.f), b = std::max(v, 0.f);
    return std::sqrt(a*a + b*b) + std::min(std::max(u,v), 0.f) - radius;
  };
  for (uint32_t row = 0; row < height; ++row) {
    const float y = (row + .5f - height * .5f) / scale;
    for (uint32_t col = 0; col < width/2; ++col) {
      const float x = std::abs(col + .5f - width * .5f) / scale;
      const float r2 = x*x + y*y;
      const float glow = 1.f / (1.f + 14.f*r2);
      const float wave = y - .32f + .28f*x*x;
      float luma = 21.f + 21.f*glow + 7.f/(1.f+900.f*wave*wave);
      float u = 132.f+5.f*glow, v = 126.f-13.f*glow;
      auto paint = [&](float d, float light, float cb, float cr) {
        const float a = saturate(.5f - d/aa);
        luma += a*(light-luma);
        u += a*(cb-u);
        v += a*(cr-v);
      };
      if (x < .32f && std::abs(y) < .32f) {
        const float r = std::sqrt(r2);
        const float ring = std::abs(r-.254f);
        paint(std::max(ring-.0016f, .202f-std::max(x,std::abs(y))), 74,133,104);
        const float bracket = box(x,y,.229f,.159f,.033f);
        paint(std::max(std::abs(bracket)-.0025f, .100f-std::abs(y)), 134,134,104);
        const float body = box(x,y,.104f,.193f,.029f);
        paint(body, 105.f-340.f*y, 134,110);
        paint(body+.0045f, 25.f+18.f*saturate(.5f-3.f*y), 134,123);
        paint(box(x,y+.169f,.020f,.003f,.003f), 95,130,123);
        paint(box(x,y-.168f,.032f,.002f,.002f), 132,129,124);
        paint(r-.126f, 90.f-400.f*y, 132,115);
        paint(r-.122f, 27,130,125);
        paint(r-.114f, 47.f+42.f*saturate(-9.f*y), 138,111);
        paint(r-.103f, 24,132,122);
        paint(r-.093f, 135.f-500.f*y, 136,78);
        paint(r-.088f, 31.f+48.f*saturate(1.f-r/.088f), 139,99);
        paint(box(x-.021f,y,.009f,.036f,.004f), 230,128,125);
      }
      const auto byte = [](float value) { return static_cast<uint8_t>(value+.5f); };
      const size_t base = static_cast<size_t>(row)*width;
      (*out)[base+col] = (*out)[base+width-1-col] = byte(luma);
      if ((row & 1u)==0 && (col & 1u)==0) {
        const size_t uv = size + static_cast<size_t>(row/2)*width;
        (*out)[uv+col] = (*out)[uv+width-2-col] = byte(u);
        (*out)[uv+col+1] = (*out)[uv+width-1-col] = byte(v);
      }
    }
  }
}

}  // namespace phonecam::vcam
