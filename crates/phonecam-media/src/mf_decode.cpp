// Synchronous Microsoft H.264 MFT, owned by the video thread. Only accept DXGI decoder surfaces.
#include <windows.h>
#include <d3d11.h>
#include <d3d10.h>
#include <mferror.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mftransform.h>
#include <wmcodecdsp.h>
#include <codecapi.h>
#include <wrl/client.h>
#include <new>
using Microsoft::WRL::ComPtr;
#define TRY(x) do { HRESULT rc = (x); if (FAILED(rc)) return rc; } while(false)
namespace {
struct Decoder {
    ComPtr<IMFTransform> mft;
    ComPtr<IMFDXGIDeviceManager> manager;
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11Texture2D> staging;
    UINT w=0,h=0;
    bool com=false,mf=false;
    ~Decoder(){
        staging.Reset(); mft.Reset(); manager.Reset(); context.Reset(); device.Reset();
        if(mf) MFShutdown();
        if(com) CoUninitialize();
    }
    HRESULT output(){
        for(DWORD i=0;i<64;i++){
            ComPtr<IMFMediaType> type;
            TRY(mft->GetOutputAvailableType(0,i,&type));
            GUID sub{};
            if(SUCCEEDED(type->GetGUID(MF_MT_SUBTYPE,&sub)) && sub==MFVideoFormat_NV12)
                return mft->SetOutputType(0,type.Get(),0);
        }
        return MF_E_INVALIDMEDIATYPE;
    }
    HRESULT init(){
        TRY(CoInitializeEx(nullptr,COINIT_MULTITHREADED)); com=true;
        TRY(MFStartup(MF_VERSION,MFSTARTUP_NOSOCKET)); mf=true;
        TRY(D3D11CreateDevice(nullptr,D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            nullptr,0,D3D11_SDK_VERSION,&device,nullptr,&context));
        ComPtr<ID3D10Multithread> mt;
        TRY(context.As(&mt)); mt->SetMultithreadProtected(TRUE);
        UINT token=0;
        TRY(MFCreateDXGIDeviceManager(&token,&manager));
        TRY(manager->ResetDevice(device.Get(),token));
        TRY(CoCreateInstance(CLSID_CMSH264DecoderMFT,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&mft)));
        ComPtr<IMFAttributes> attrs;
        TRY(mft->GetAttributes(&attrs));
        TRY(attrs->SetUINT32(MF_LOW_LATENCY,TRUE));
        TRY(mft->ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER,reinterpret_cast<ULONG_PTR>(manager.Get())));
        ComPtr<IMFMediaType> input;
        TRY(MFCreateMediaType(&input));
        TRY(input->SetGUID(MF_MT_MAJOR_TYPE,MFMediaType_Video));
        TRY(input->SetGUID(MF_MT_SUBTYPE,MFVideoFormat_H264));
        TRY(MFSetAttributeSize(input.Get(),MF_MT_FRAME_SIZE,w,h));
        TRY(input->SetUINT32(MF_MT_INTERLACE_MODE,MFVideoInterlace_Progressive));
        TRY(mft->SetInputType(0,input.Get(),0));
        TRY(output());
        TRY(mft->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,0));
        return mft->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM,0);
    }
    HRESULT decode(const BYTE* data,DWORD len,LONGLONG* time,BYTE* dst){
        ComPtr<IMFSample> sample;
        ComPtr<IMFMediaBuffer> bytes;
        TRY(MFCreateSample(&sample)); TRY(MFCreateMemoryBuffer(len,&bytes));
        BYTE* p=nullptr; TRY(bytes->Lock(&p,nullptr,nullptr));
        memcpy(p,data,len); TRY(bytes->Unlock()); TRY(bytes->SetCurrentLength(len));
        TRY(sample->AddBuffer(bytes.Get())); TRY(sample->SetSampleTime(*time));
        TRY(mft->ProcessInput(0,sample.Get(),0));
        for(unsigned attempt=0;attempt<2;attempt++){
            DWORD status=0;
            MFT_OUTPUT_DATA_BUFFER out{};
            auto hr=mft->ProcessOutput(0,1,&out,&status);
            if(out.pEvents)out.pEvents->Release();
            ComPtr<IMFSample> frame; frame.Attach(out.pSample);
            if(hr==MF_E_TRANSFORM_STREAM_CHANGE){ TRY(output());continue; }
            TRY(hr);
            if(!frame)return E_FAIL;
            TRY(frame->GetSampleTime(time));
            ComPtr<IMFMediaBuffer> buffer; TRY(frame->GetBufferByIndex(0,&buffer));
            ComPtr<IMFDXGIBuffer> dx; TRY(buffer.As(&dx));
            ComPtr<ID3D11Texture2D> tex;
            TRY(dx->GetResource(IID_PPV_ARGS(&tex)));
            UINT index; TRY(dx->GetSubresourceIndex(&index));
            D3D11_TEXTURE2D_DESC d{}; tex->GetDesc(&d);
            if(d.Format!=DXGI_FORMAT_NV12 || !(d.BindFlags&D3D11_BIND_DECODER) ||
               d.Width<w || d.Height<h || d.Width>w+63 || d.Height>h+63 ||
               index>=d.ArraySize || d.MipLevels!=1)return E_FAIL;
            if(!staging){
                d.ArraySize=1; d.BindFlags=0; d.MiscFlags=0; d.Usage=D3D11_USAGE_STAGING;
                d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
                TRY(device->CreateTexture2D(&d,nullptr,&staging));
            }
            D3D11_TEXTURE2D_DESC prev{}; staging->GetDesc(&prev);
            if(prev.Width!=d.Width || prev.Height!=d.Height)return E_FAIL;
            context->CopySubresourceRegion(staging.Get(),0,0,0,0,tex.Get(),index,nullptr);
            D3D11_MAPPED_SUBRESOURCE map{};
            TRY(context->Map(staging.Get(),0,D3D11_MAP_READ,0,&map));
            auto y=static_cast<const BYTE*>(map.pData);
            for(UINT j=0;j<h;j++)memcpy(dst+j*w,y+j*map.RowPitch,w);
            auto uv=y+d.Height*map.RowPitch;
            BYTE* u=dst+w*h; BYTE* v=u+w*h/4;
            for(UINT j=0;j<h/2;j++,uv+=map.RowPitch)
                for(UINT i=0;i<w;i+=2){*u++=uv[i];*v++=uv[i+1];}
            context->Unmap(staging.Get(),0);
            return S_OK;
        }
        return E_FAIL;
    }
};
}
extern "C" void* cw_open(UINT w,UINT h){
    auto d=new(std::nothrow) Decoder;
    if(!d)return nullptr;
    d->w=w;d->h=h;
    auto hr=d->init();
    if(FAILED(hr)){delete d;return nullptr;}
    return d;
}
extern "C" void cw_close(void* d){delete static_cast<Decoder*>(d);}
extern "C" HRESULT cw_decode(void* d,const BYTE* data,DWORD len,LONGLONG* time,BYTE* dst){
    return static_cast<Decoder*>(d)->decode(data,len,time,dst);
}
