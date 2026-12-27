// Windows voice capture DMO. Source mode owns the default communications
// microphone and (for AEC) the synchronized render reference, entirely locally.
#include <windows.h>
#include <mediaobj.h>
#include <uuids.h>
#include <wmcodecdsp.h>
#include <propsys.h>
#include <wrl/client.h>
#include <new>
using Microsoft::WRL::ComPtr;

namespace {
class Block final : public IMediaBuffer {
    LONG refs = 1;
public:
    BYTE data[8192]{};
    DWORD used = 0;
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** p) override {
        if (!p) return E_POINTER;
        *p = nullptr;
        if (id != IID_IUnknown && id != __uuidof(IMediaBuffer)) return E_NOINTERFACE;
        *p = static_cast<IMediaBuffer*>(this);
        AddRef();
        return S_OK;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override {
        ULONG n = InterlockedDecrement(&refs);
        if (!n) delete this;
        return n;
    }
    HRESULT STDMETHODCALLTYPE SetLength(DWORD n) override {
        if (n > sizeof(data)) return E_INVALIDARG;
        used = n;
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetMaxLength(DWORD* n) override {
        if (!n) return E_POINTER;
        *n = sizeof(data);
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetBufferAndLength(BYTE** bytes, DWORD* n) override {
        if (bytes) *bytes = data;
        if (n) *n = used;
        return S_OK;
    }
};

#define CHECK_MIC(expr) do { HRESULT hr_ = (expr); if (FAILED(hr_)) return hr_; } while (false)
struct Microphone {
    ComPtr<IMediaObject> dsp;
    ComPtr<Block> block;
    bool com = false;
    ~Microphone() {
        if (dsp) dsp->FreeStreamingResources();
        dsp.Reset();
        block.Reset();
        if (com) CoUninitialize();
    }
    HRESULT start(bool echo) {
        CHECK_MIC(CoInitializeEx(nullptr, COINIT_MULTITHREADED));
        com = true;
        CHECK_MIC(CoCreateInstance(CLSID_CWMAudioAEC, nullptr, CLSCTX_INPROC_SERVER,
                                   IID_PPV_ARGS(&dsp)));
        ComPtr<IPropertyStore> props;
        CHECK_MIC(dsp.As(&props));
        PROPVARIANT value{};
        value.vt = VT_BOOL;
        value.boolVal = VARIANT_TRUE;
        CHECK_MIC(props->SetValue(MFPKEY_WMAAECMA_DMO_SOURCE_MODE, value));
        value.vt = VT_I4;
        value.lVal = echo ? SINGLE_CHANNEL_AEC : SINGLE_CHANNEL_NSAGC;
        CHECK_MIC(props->SetValue(MFPKEY_WMAAECMA_SYSTEM_MODE, value));
        value.lVal = -1; // -1 for both capture and render devices
        CHECK_MIC(props->SetValue(MFPKEY_WMAAECMA_DEVICE_INDEXES, value));
        WAVEFORMATEX fmt{ WAVE_FORMAT_PCM, 1, 16000, 32000, 2, 16, 0 };
        DMO_MEDIA_TYPE type{};
        type.majortype = MEDIATYPE_Audio;
        type.subtype = MEDIASUBTYPE_PCM;
        type.bFixedSizeSamples = TRUE;
        type.lSampleSize = 2;
        type.formattype = FORMAT_WaveFormatEx;
        type.cbFormat = sizeof(fmt);
        type.pbFormat = reinterpret_cast<BYTE*>(&fmt);
        CHECK_MIC(dsp->SetOutputType(0, &type, 0));
        block.Attach(new(std::nothrow) Block);
        if (!block) return E_OUTOFMEMORY;
        return dsp->AllocateStreamingResources();
    }
};
}
extern "C" HRESULT cw_mic_open(int echo, void** handle) {
    auto* mic = new(std::nothrow) Microphone;
    if (!mic) return E_OUTOFMEMORY;
    HRESULT hr = mic->start(echo != 0);
    if (FAILED(hr)) { delete mic; return hr; }
    *handle = mic;
    return S_OK;
}
extern "C" HRESULT cw_mic_read(void* handle, BYTE* dst, DWORD capacity, DWORD* count) {
    auto* mic = static_cast<Microphone*>(handle);
    mic->block->used = 0;
    DMO_OUTPUT_DATA_BUFFER output{};
    output.pBuffer = mic->block.Get();
    DWORD status = 0;
    CHECK_MIC(mic->dsp->ProcessOutput(0, 1, &output, &status));
    DWORD n = mic->block->used;
    if (n > capacity || n % 2) return E_UNEXPECTED;
    memcpy(dst, mic->block->data, n);
    *count = n;
    return S_OK;
}
extern "C" void cw_mic_close(void* handle) { delete static_cast<Microphone*>(handle); }
