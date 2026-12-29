// DirectShow compatibility for a selected video-only input. All COM graph
// operations stay on the caller's MTA. Never render to a window or speaker.
#define NOMINMAX
#include <algorithm>
#include <chrono>
#include <condition_variable>
#include <dshow.h>
#include <memory>
#include <mutex>
#include <string_view>
#include <vector>
#include <windows.h>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;

namespace {
// Windows ships these interfaces in qedit.dll but no longer ships qedit.h.
struct __declspec(uuid("0579154A-2B53-4994-B0D0-E773148EFF85")) Callback : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE SampleCB(double, IMediaSample *) = 0;
    virtual HRESULT STDMETHODCALLTYPE BufferCB(double, BYTE *, long) = 0;
};
struct __declspec(uuid("6B652FFF-11FE-4FCE-92AD-0266B5D7C78F")) Grabber : IUnknown {
    virtual HRESULT STDMETHODCALLTYPE SetOneShot(BOOL) = 0;
    virtual HRESULT STDMETHODCALLTYPE SetMediaType(const AM_MEDIA_TYPE *) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetConnectedMediaType(AM_MEDIA_TYPE *) = 0;
    virtual HRESULT STDMETHODCALLTYPE SetBufferSamples(BOOL) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetCurrentBuffer(long *, long *) = 0;
    virtual HRESULT STDMETHODCALLTYPE GetCurrentSample(IMediaSample **) = 0;
    virtual HRESULT STDMETHODCALLTYPE SetCallback(Callback *, long) = 0;
};
constexpr GUID grabId = {0xC1F400A0, 0x3F08, 0x11D3, {0x9F, 0x0B, 0, 0x60, 0x08, 0x03, 0x9E, 0x37}};
constexpr GUID nullId = {0xC1F400A4, 0x3F08, 0x11D3, {0x9F, 0x0B, 0, 0x60, 0x08, 0x03, 0x9E, 0x37}};
#define CHECK(call)                                                                                \
    do {                                                                                           \
        HRESULT hr_ = (call);                                                                      \
        if (FAILED(hr_))                                                                           \
            return hr_;                                                                            \
    } while (0)

struct Sink final : Callback {
    LONG refs = 1;
    std::mutex lock;
    std::condition_variable ready;
    std::vector<BYTE> data;
    bool fresh = false;
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void **p) override {
        if (!p)
            return E_POINTER;
        *p = nullptr;
        if (id != IID_IUnknown && id != __uuidof(Callback))
            return E_NOINTERFACE;
        *p = static_cast<Callback *>(this);
        AddRef();
        return S_OK;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override {
        LONG count = InterlockedDecrement(&refs);
        if (!count)
            delete this;
        return count;
    }
    HRESULT STDMETHODCALLTYPE SampleCB(double, IMediaSample *) override { return E_NOTIMPL; }
    HRESULT STDMETHODCALLTYPE BufferCB(double, BYTE *bytes, long length) override {
        if (!bytes || length <= 0 || size_t(length) != data.size())
            return E_INVALIDARG;
        {
            std::lock_guard<std::mutex> guard(lock);
            memcpy(data.data(), bytes, data.size());
            fresh = true;
        }
        ready.notify_one();
        return S_OK;
    }
};

// Capture and video aliases have different category GUIDs after the PnP instance.
bool same_device(const wchar_t *a, const wchar_t *b) {
    if (!_wcsicmp(a, b))
        return true;
    std::wstring_view left(a), right(b);
    auto end = left.find(L"#{");
    if (end == std::wstring_view::npos || end != right.find(L"#{") || end < 12)
        return false;
    auto category = [end](std::wstring_view path) {
        if (path.size() < end + 39 || path[end + 38] != L'}')
            return false;
        for (size_t i = 0; i < 36; ++i) {
            auto ch = path[end + 2 + i];
            if (i == 8 || i == 13 || i == 18 || i == 23) {
                if (ch != L'-')
                    return false;
            } else if (!iswxdigit(ch))
                return false;
        }
        return true;
    };
    return !_wcsnicmp(a, b, end) && category(left) && category(right) &&
           !_wcsicmp(a + end + 39, b + end + 39);
}

HRESULT bind(const wchar_t *link, IBaseFilter **out) {
    ComPtr<ICreateDevEnum> sys;
    CHECK(CoCreateInstance(CLSID_SystemDeviceEnum, nullptr, CLSCTX_INPROC_SERVER,
                           IID_PPV_ARGS(&sys)));
    ComPtr<IEnumMoniker> list;
    CHECK(sys->CreateClassEnumerator(CLSID_VideoInputDeviceCategory, &list, 0));
    if (!list)
        return VFW_E_NOT_FOUND;
    ComPtr<IMoniker> item;
    while (list->Next(1, item.ReleaseAndGetAddressOf(), nullptr) == S_OK) {
        ComPtr<IPropertyBag> bag;
        if (FAILED(item->BindToStorage(nullptr, nullptr, IID_PPV_ARGS(&bag))))
            continue;
        VARIANT v{};
        const bool match = SUCCEEDED(bag->Read(L"DevicePath", &v, nullptr)) && v.vt == VT_BSTR &&
                           v.bstrVal && SysStringLen(v.bstrVal) == wcslen(v.bstrVal) &&
                           same_device(v.bstrVal, link);
        VariantClear(&v);
        if (match)
            return item->BindToObject(nullptr, nullptr, IID_IBaseFilter,
                                      reinterpret_cast<void **>(out));
    }
    return VFW_E_NOT_FOUND;
}
struct Mode {
    int width, height, interval;
};
struct Type {
    AM_MEDIA_TYPE mt{};
    Type() = default;
    Type(const Type &) = delete;
    Type &operator=(const Type &) = delete;
    ~Type() {
        CoTaskMemFree(mt.pbFormat);
        if (mt.pUnk)
            mt.pUnk->Release();
    }
    bool read(Mode &m) const {
        if (mt.subtype != MEDIASUBTYPE_YUY2 || mt.formattype != FORMAT_VideoInfo || !mt.pbFormat ||
            mt.cbFormat < sizeof(VIDEOINFOHEADER))
            return false;
        const auto &v = *reinterpret_cast<const VIDEOINFOHEADER *>(mt.pbFormat);
        const auto w = v.bmiHeader.biWidth, h = v.bmiHeader.biHeight;
        if (w < 2 || w > 3840 || h < 2 || h > 2160 || (w | h) & 1 || v.AvgTimePerFrame < 1 ||
            v.AvgTimePerFrame > 10000000)
            return false;
        m = {int(w), int(h), int(v.AvgTimePerFrame)};
        return true;
    }
};
struct Session {
    ComPtr<IBaseFilter> input;
    ComPtr<Sink> sink;
    ComPtr<IGraphBuilder> graph;
    ComPtr<IMediaControl> control;
    ComPtr<Grabber> grab;
    ~Session() {
        if (control)
            control->Stop();
        if (grab)
            grab->SetCallback(nullptr, 1);
    }
    HRESULT open(const wchar_t *link, const Mode *wanted, Mode *modes, int *count, Mode *actual) {
        ComPtr<IBaseFilter> filter, renderer;
        CHECK(bind(link, &input));
        CHECK(CoCreateInstance(CLSID_FilterGraph, nullptr, CLSCTX_INPROC_SERVER,
                               IID_PPV_ARGS(&graph)));
        ComPtr<ICaptureGraphBuilder2> builder;
        CHECK(CoCreateInstance(CLSID_CaptureGraphBuilder2, nullptr, CLSCTX_INPROC_SERVER,
                               IID_PPV_ARGS(&builder)));
        CHECK(builder->SetFiltergraph(graph.Get()));
        CHECK(graph->AddFilter(input.Get(), L"Input"));
        ComPtr<IAMStreamConfig> cfg;
        CHECK(builder->FindInterface(&PIN_CATEGORY_CAPTURE, &MEDIATYPE_Video, input.Get(),
                                     IID_PPV_ARGS(&cfg)));
        int n = 0, bytes = 0;
        CHECK(cfg->GetNumberOfCapabilities(&n, &bytes));
        if (bytes <= 0 || bytes > 65536)
            return E_INVALIDARG;
        std::vector<BYTE> caps(bytes);
        *count = 0;
        int selected = -1;
        for (int i = 0; i < std::min(n, 256) && *count < 64; ++i) {
            AM_MEDIA_TYPE *raw = nullptr;
            if (FAILED(cfg->GetStreamCaps(i, &raw, caps.data())) || !raw)
                continue;
            Type t;
            t.mt = *raw;
            CoTaskMemFree(raw);
            Mode m{};
            if (!t.read(m))
                continue;
            auto equal = [m](const Mode &other) {
                return m.width == other.width && m.height == other.height &&
                       m.interval == other.interval;
            };
            if (std::any_of(modes, modes + *count, equal))
                continue;
            modes[(*count)++] = m;
            if (selected < 0 && (!wanted || equal(*wanted)))
                selected = i;
        }
        if (selected < 0)
            return VFW_E_INVALIDMEDIATYPE;
        // SetFormat may change the list. Finish enumeration before selecting a type.
        AM_MEDIA_TYPE *raw = nullptr;
        CHECK(cfg->GetStreamCaps(selected, &raw, caps.data()));
        if (!raw)
            return VFW_E_INVALIDMEDIATYPE;
        Type chosen;
        chosen.mt = *raw;
        CoTaskMemFree(raw);
        Mode requested{};
        if (!chosen.read(requested))
            return VFW_E_INVALIDMEDIATYPE;
        CHECK(cfg->SetFormat(&chosen.mt));
        CHECK(CoCreateInstance(grabId, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&filter)));
        CHECK(CoCreateInstance(nullId, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&renderer)));
        CHECK(filter.As(&grab));
        AM_MEDIA_TYPE request{};
        request.majortype = MEDIATYPE_Video;
        request.subtype = MEDIASUBTYPE_YUY2;
        request.formattype = FORMAT_VideoInfo;
        CHECK(grab->SetMediaType(&request));
        CHECK(graph->AddFilter(filter.Get(), L"Frames"));
        CHECK(graph->AddFilter(renderer.Get(), L"Discard"));
        CHECK(builder->RenderStream(&PIN_CATEGORY_CAPTURE, &MEDIATYPE_Video, input.Get(),
                                    filter.Get(), renderer.Get()));
        Type connected;
        CHECK(grab->GetConnectedMediaType(&connected.mt));
        if (!connected.read(*actual) || actual->width != requested.width ||
            actual->height != requested.height)
            return VFW_E_INVALIDMEDIATYPE;
        sink.Attach(new Sink);
        sink->data.resize(size_t(actual->width) * actual->height * 2);
        CHECK(grab->SetCallback(sink.Get(), 1));
        CHECK(graph.As(&control));
        CHECK(control->Run());
        return S_OK;
    }
};
} // namespace
extern "C" int cw_video_same_device(const wchar_t *a, const wchar_t *b) noexcept {
    return same_device(a, b);
}
extern "C" HRESULT cw_video_open(const wchar_t *link, const Mode *wanted, Mode *modes, int *count,
                                 Mode *actual, void **handle) noexcept {
    if (!link || !modes || !count || !actual || !handle)
        return E_POINTER;
    *handle = nullptr;
    try {
        auto s = std::make_unique<Session>();
        CHECK(s->open(link, wanted, modes, count, actual));
        *handle = s.release();
        return S_OK;
    } catch (...) {
        return E_FAIL;
    }
}
extern "C" IUnknown *cw_video_input(void *handle) noexcept {
    auto *input = static_cast<Session *>(handle)->input.Get();
    input->AddRef();
    return input;
}
extern "C" int cw_video_read(void *handle, BYTE *dst, size_t bytes) noexcept {
    try {
        auto &sink = *static_cast<Session *>(handle)->sink.Get();
        if (bytes != sink.data.size())
            return -1;
        std::unique_lock<std::mutex> guard(sink.lock);
        if (!sink.ready.wait_for(guard, std::chrono::milliseconds(80), [&] { return sink.fresh; }))
            return 0;
        memcpy(dst, sink.data.data(), bytes);
        sink.fresh = false;
        return 1;
    } catch (...) {
        return -1;
    }
}
extern "C" void cw_video_close(void *handle) noexcept { delete static_cast<Session *>(handle); }
