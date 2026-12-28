"""Prepare an isolated, unsigned Win11 WaveRT development build from Microsoft source."""
import re
import shutil
import subprocess
import sys
from pathlib import Path

REV = "bc620750290b6bd463a8168ade5e54255ab9cac7"
root, out = map(Path, sys.argv[1:])
if subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip() != REV:
    raise SystemExit("Unexpected driver sample revision")

# Export tracked files only. Never build project scripts from the checkout.
sample = "audio/simpleaudiosample/Source/"
src = out / "src"
pkg = out / "package"
pkg.mkdir(parents=True, exist_ok=False)
for name in subprocess.check_output(["git", "-C", root, "ls-tree", "-r", "--name-only", REV, sample], text=True).splitlines():
    if name.endswith((".h", ".cpp", ".inx")):
        dest = src / name[len(sample):]
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(subprocess.check_output(["git", "-C", root, "show", REV + ":" + name]))
(out / "LICENSE-MS-PL").write_bytes(subprocess.check_output(["git", "-C", root, "show", REV + ":LICENSE"]))
shutil.copy(Path(__file__).with_name("AudioBridge.h"), src / "Inc")


def edit(path, before, after):
    file = src / path
    text = file.read_text(encoding="utf-8-sig")
    if text.count(before) != 1:
        raise ValueError(before)
    file.write_text(text.replace(before, after), encoding="utf-8")


def cut(path, first, end):
    text = (src / path).read_text(encoding="utf-8-sig")
    start = text.index(first)
    edit(path, text[start:text.index(end, start)], "")


# Both miniports share the same nonpaged adapter, never a process-global FIFO.
decl = "DECLARE_INTERFACE_(IAdapterCommon, IUnknown)\n{"
edit("Inc/common.h", decl, '#include "AudioBridge.h"\n' + decl + """
    // Callers include pageable PortCls control methods. Raise IRQL only
    // inside this resident, non-inlined section, never across the call.
    KSPIN_LOCK cableLock{};
    AudioBridge cable;
    enum class Control { Mute, Protect, Close };
    __declspec(noinline) __declspec(code_seg(".text"))
    void CableControl(Control op, bool value) {
        KIRQL level;
        KeAcquireSpinLock(&cableLock, &level);
        switch (op) {
        case Control::Mute: cable.mute(value); break;
        case Control::Protect: cable.protect(value); break;
        case Control::Close:
            cable.running(value, false);
            if (!value) cable.protect(false);
            break;
        }
        KeReleaseSpinLock(&cableLock, level);
    }
""")
init = 'DPF_ENTER(("[CAdapterCommon::Init]"));'
edit("Main/common.cpp", init, init + "\n    KeInitializeSpinLock(&cableLock);")
edit("Filters/micarray1toptable.h", "&KSNODETYPE_MICROPHONE_ARRAY,", "&KSNODETYPE_MICROPHONE,")
cut("Filters/micarray1toptable.h", "    {\n        &KSPROPSETID_Audio,\n        KSPROPERTY_AUDIO_MIC_ARRAY_GEOMETRY,", "};")
cpp = "Main/minwavertstream.cpp"
hdr = "Main/minwavertstream.h"
edit(hdr, "    CSaveData                   m_SaveData;", "")
edit(hdr, "    ToneGenerator               m_ToneGenerator;", "")
cut(cpp, "    if (m_bCapture)\n    {\n        ReadRegistrySettings();", "    //\n    // Register this stream.")
cut(cpp, "    if (!m_bCapture && (!g_DoNotCreateDataFiles))", "    PHYSICAL_ADDRESS highAddress;")
cut(cpp, "            if (!m_bCapture && !g_DoNotCreateDataFiles)", "            break;")
edit(cpp, "    m_KsState = State_;", """    if (m_KsState != State_) {
        auto adapter = m_pMiniport->GetAdapterCommObj();
        KIRQL level;
        KeAcquireSpinLock(&adapter->cableLock, &level);
        adapter->cable.running(m_bCapture != FALSE, State_ == KSSTATE_RUN);
        KeReleaseSpinLock(&adapter->cableLock, level);
    }
    m_KsState = State_;""")
edit(cpp, """        if (!g_DoNotCreateDataFiles)
        {
            // Read from buffer and write to a file.
            ReadBytes(ByteDisplacement);
        }""", "        ReadBytes(ByteDisplacement);")
edit(cpp, "ULONG       ulOldContentId = contentId;", "ULONG       ulOldContentId = m_ulContentId;")
edit(cpp, "m_SaveData.Disable(drmRights->CopyProtect);", """if (!m_bCapture) {
        auto adapter = m_pMiniport->GetAdapterCommObj();
        adapter->CableControl(IAdapterCommon::Control::Protect,
            !NT_SUCCESS(ntStatus) || !drmRights || drmRights->CopyProtect || drmRights->DigitalOutputDisable);
    }""")
for old, op in [("m_ToneGenerator.GenerateSine", "capture"), ("m_SaveData.WriteData", "render")]:
    edit(cpp, old + "(m_pDmaBuffer + bufferOffset, runWrite);", f"""auto adapter = m_pMiniport->GetAdapterCommObj();
        KIRQL level;
        KeAcquireSpinLock(&adapter->cableLock, &level);
        adapter->cable.{op}(m_pDmaBuffer + bufferOffset, runWrite, KeQueryInterruptTime() / 10000);
        KeReleaseSpinLock(&adapter->cableLock, level);""")

cut("Main/common.cpp", "    // Initialize SaveData class.", "Done:")
edit("Main/common.cpp", "    CSaveData::DestroyWorkItems();", "")
inf = (src / "Main/SimpleAudioSample.inx").read_text(encoding="utf-8-sig")
inf = inf[:inf.index("[SignatureAttributes]")] + inf[inf.index("[Manufacturer]"):]
inf = re.sub("simpleaudiosample", "CamWispAudio", inf, flags=re.I)
inf = inf.replace("$ARCH$", "amd64").replace("$KMDFVERSION$", "1.33")
inf = inf.replace("02/22/2016, 1.0.0.1", "01/01/2026, 1.8.1.0")
inf = re.sub("TODO-Set-\\w+", "CamWisp", inf)
inf = re.sub("Virtual Audio Device .*?Sample", "CamWisp Audio", inf)
inf = re.sub("Simple Audio Sample (Wave|Topology) Speaker", "CamWisp Send", inf)
inf = re.sub("(Simple Audio Sample (Wave|Topology)|Internal) Microphone Array - Front", "CamWisp Audio", inf)
association = r"HKR,EP\0,%PKEY_AudioEndpoint_Association%,,%KSNODETYPE_ANY%"
if inf.count(association) != 2:
    raise ValueError("Endpoint association mismatch")
inf = inf.replace(association, association + "\n" +
                  r'HKR,EP\0,"{F3E80BEF-1723-4FF2-BCC4-7F83DC5E46D4},3",0x00010001,0x305')
(pkg / "CamWispAudio.inf").write_text(inf, encoding="utf-16")

edit("Main/common.cpp", "        m_pHW->SetMixerMute(Index, Channel, Value);", """        CableControl(Control::Mute, Value != FALSE);
        m_pHW->SetMixerMute(Index, Channel, Value);""")
# Cancel callbacks before releasing anything visible to the timer.
stream = (src / cpp).read_text(encoding="utf-8-sig")
timer = stream[stream.index("    if (m_pNotificationTimer)"):stream.index("    DPF_ENTER(")]
if "KeFlushQueuedDpcs();" not in timer:
    raise ValueError("Notification teardown mismatch")
edit(cpp, timer, "")
release = "    if (NULL != m_pMiniport)"
edit(cpp, release, timer + release)
closed = "            m_pMiniport->StreamClosed(m_ulPin, this);"
edit(cpp, closed, """            auto adapter = m_pMiniport->GetAdapterCommObj();
            adapter->CableControl(IAdapterCommon::Control::Close, m_bCapture != FALSE);
""" + closed)
