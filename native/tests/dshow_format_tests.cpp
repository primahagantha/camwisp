#include <windows.h>
#include <dshow.h>
#include <wrl/client.h>

#include <cstdio>

#define CHECK(expr) do { if (!(expr)) { \
  std::fprintf(stderr, "DirectShow check failed at line %d: %s\n", __LINE__, #expr); \
  return false; \
} } while (false)

namespace {

using Microsoft::WRL::ComPtr;

struct MediaType {
  AM_MEDIA_TYPE value{};
  ~MediaType() {
    if (value.pUnk) value.pUnk->Release();
    CoTaskMemFree(value.pbFormat);
  }
};

bool CheckNegotiatedFormat(IPin* pin, IAMStreamConfig* config,
                           const GUID& subtype, LONG width, LONG height) {
  MediaType connected;
  CHECK(SUCCEEDED(pin->ConnectionMediaType(&connected.value)));
  AM_MEDIA_TYPE* allocated = nullptr;
  CHECK(SUCCEEDED(config->GetFormat(&allocated)) && allocated);
  MediaType reported{*allocated};
  CoTaskMemFree(allocated);
  const auto matches = [&](const AM_MEDIA_TYPE& mt) {
    if (mt.subtype != subtype || mt.formattype != FORMAT_VideoInfo ||
        mt.cbFormat < sizeof(VIDEOINFOHEADER) || !mt.pbFormat) return false;
    const auto* video = reinterpret_cast<const VIDEOINFOHEADER*>(mt.pbFormat);
    return video->bmiHeader.biWidth == width && video->bmiHeader.biHeight == height;
  };
  CHECK(matches(connected.value));
  CHECK(matches(reported.value));
  const auto* connectedVideo = reinterpret_cast<const VIDEOINFOHEADER*>(connected.value.pbFormat);
  const auto* reportedVideo = reinterpret_cast<const VIDEOINFOHEADER*>(reported.value.pbFormat);
  CHECK(connectedVideo->AvgTimePerFrame == reportedVideo->AvgTimePerFrame);
  return true;
}

bool TestConnectedFormatReset(HMODULE dll) {
  const auto getFactory = reinterpret_cast<decltype(&DllGetClassObject)>(
      GetProcAddress(dll, "DllGetClassObject"));
  CHECK(getFactory);
  CLSID camera{};
  CHECK(SUCCEEDED(CLSIDFromString(L"{C84A21E7-4F3B-4E91-9A2D-6D7E5C1B8A42}", &camera)));

  ComPtr<IClassFactory> factory;
  CHECK(SUCCEEDED(getFactory(camera, IID_PPV_ARGS(&factory))));
  ComPtr<IBaseFilter> source;
  CHECK(SUCCEEDED(factory->CreateInstance(nullptr, IID_PPV_ARGS(&source))));
  ComPtr<IPin> output;
  CHECK(SUCCEEDED(source->FindPin(L"Capture", &output)));
  ComPtr<IAMStreamConfig> config;
  CHECK(SUCCEEDED(output.As(&config)));

  ComPtr<IGraphBuilder> graph;
  CHECK(SUCCEEDED(CoCreateInstance(CLSID_FilterGraph, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&graph))));
  CHECK(SUCCEEDED(graph->AddFilter(source.Get(), L"CamWisp")));
  CLSID nullRenderer{};
  CHECK(SUCCEEDED(CLSIDFromString(L"{C1F400A4-3F08-11D3-9F0B-006008039E37}", &nullRenderer)));
  ComPtr<IBaseFilter> sink;
  CHECK(SUCCEEDED(CoCreateInstance(nullRenderer, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&sink))));
  CHECK(SUCCEEDED(graph->AddFilter(sink.Get(), L"Null Renderer")));
  ComPtr<IEnumPins> enumerator;
  CHECK(SUCCEEDED(sink->EnumPins(&enumerator)));
  ComPtr<IPin> input;
  CHECK(enumerator->Next(1, &input, nullptr) == S_OK);

  int count = 0;
  int size = 0;
  CHECK(SUCCEEDED(config->GetNumberOfCapabilities(&count, &size)));
  CHECK(size == static_cast<int>(sizeof(VIDEO_STREAM_CONFIG_CAPS)));
  VIDEO_STREAM_CONFIG_CAPS capabilities{};
  bool connected = false;
  for (int i = 0; i < count; ++i) {
    AM_MEDIA_TYPE* allocated = nullptr;
    CHECK(config->GetStreamCaps(i, &allocated, reinterpret_cast<BYTE*>(&capabilities)) == S_OK);
    CHECK(allocated);
    MediaType mt{*allocated};
    CoTaskMemFree(allocated);
    if (mt.value.subtype != MEDIASUBTYPE_NV12 || capabilities.InputSize.cx != 640 ||
        capabilities.InputSize.cy != 480) continue;
    CHECK(SUCCEEDED(graph->ConnectDirect(output.Get(), input.Get(), &mt.value)));
    connected = true;
    break;
  }
  CHECK(connected);
  CHECK(CheckNegotiatedFormat(output.Get(), config.Get(), MEDIASUBTYPE_NV12, 640, 480));

  AM_MEDIA_TYPE invalid{};
  invalid.majortype = MEDIATYPE_Audio;
  CHECK(config->SetFormat(&invalid) == VFW_E_INVALIDMEDIATYPE);
  CHECK(CheckNegotiatedFormat(output.Get(), config.Get(), MEDIASUBTYPE_NV12, 640, 480));

  CHECK(config->SetFormat(nullptr) == S_OK);
  CHECK(CheckNegotiatedFormat(output.Get(), config.Get(), MEDIASUBTYPE_YUY2, 1920, 1080));
  return true;
}

}  // namespace

int wmain(int argc, wchar_t** argv) {
  if (argc != 2 || FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED))) return 1;
  const HMODULE dll = LoadLibraryExW(argv[1], nullptr,
      LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
  const bool success = dll && TestConnectedFormatReset(dll);
  if (dll) FreeLibrary(dll);
  CoUninitialize();
  return success ? 0 : 1;
}
