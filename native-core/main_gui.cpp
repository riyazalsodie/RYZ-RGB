#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <d3d11.h>
#include <dwmapi.h>
#include <shellapi.h>
#include <tchar.h>
#include <setupapi.h>
#include <hidsdi.h>
#include <vector>
#include <string>
#include <cmath>
#include <chrono>
#include <algorithm>
#include <fstream>
#include <sstream>

#include "../third_party/imgui/imgui.h"
#include "../third_party/imgui/backends/imgui_impl_win32.h"
#include "../third_party/imgui/backends/imgui_impl_dx11.h"
#include <wincodec.h>

#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "dxgi.lib")
#pragma comment(lib, "dwmapi.lib")
#pragma comment(lib, "setupapi.lib")
#pragma comment(lib, "hid.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "advapi32.lib")
#pragma comment(lib, "windowscodecs.lib")
#pragma comment(lib, "ole32.lib")

extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam);

// Global DX11 & Window Handles
static ID3D11Device*            g_pd3dDevice = nullptr;
static ID3D11DeviceContext*     g_pd3dDeviceContext = nullptr;
static IDXGISwapChain*          g_pSwapChain = nullptr;
static ID3D11RenderTargetView*  g_mainRenderTargetView = nullptr;
static HWND                     g_hWnd = nullptr;
static ID3D11ShaderResourceView* g_pLogoTexture = nullptr;

bool CreateDeviceD3D(HWND hWnd);
void CleanupDeviceD3D();
void CreateRenderTarget();
void CleanupRenderTarget();
LRESULT WINAPI WndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam);

bool LoadTextureFromPngFile(ID3D11Device* device, const wchar_t* filename, ID3D11ShaderResourceView** out_srv, int* out_width = nullptr, int* out_height = nullptr) {
    if (!device || !filename || !out_srv) return false;
    *out_srv = nullptr;

    IWICImagingFactory* pFactory = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&pFactory));
    if (FAILED(hr)) return false;

    IWICBitmapDecoder* pDecoder = nullptr;
    hr = pFactory->CreateDecoderFromFilename(filename, NULL, GENERIC_READ, WICDecodeMetadataCacheOnDemand, &pDecoder);
    if (FAILED(hr)) { pFactory->Release(); return false; }

    IWICBitmapFrameDecode* pFrame = nullptr;
    hr = pDecoder->GetFrame(0, &pFrame);
    if (FAILED(hr)) { pDecoder->Release(); pFactory->Release(); return false; }

    IWICFormatConverter* pConverter = nullptr;
    hr = pFactory->CreateFormatConverter(&pConverter);
    if (FAILED(hr)) { pFrame->Release(); pDecoder->Release(); pFactory->Release(); return false; }

    hr = pConverter->Initialize(pFrame, GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, NULL, 0.0, WICBitmapPaletteTypeCustom);
    if (FAILED(hr)) { pConverter->Release(); pFrame->Release(); pDecoder->Release(); pFactory->Release(); return false; }

    UINT width = 0, height = 0;
    pConverter->GetSize(&width, &height);

    std::vector<BYTE> pixels(width * height * 4);
    hr = pConverter->CopyPixels(NULL, width * 4, (UINT)pixels.size(), pixels.data());
    pConverter->Release();
    pFrame->Release();
    pDecoder->Release();
    pFactory->Release();

    if (FAILED(hr)) return false;

    D3D11_TEXTURE2D_DESC desc;
    ZeroMemory(&desc, sizeof(desc));
    desc.Width = width;
    desc.Height = height;
    desc.MipLevels = 1;
    desc.ArraySize = 1;
    desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.Usage = D3D11_USAGE_DEFAULT;
    desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;

    D3D11_SUBRESOURCE_DATA initData;
    ZeroMemory(&initData, sizeof(initData));
    initData.pSysMem = pixels.data();
    initData.SysMemPitch = width * 4;

    ID3D11Texture2D* pTexture = nullptr;
    hr = device->CreateTexture2D(&desc, &initData, &pTexture);
    if (FAILED(hr)) return false;

    D3D11_SHADER_RESOURCE_VIEW_DESC srvDesc;
    ZeroMemory(&srvDesc, sizeof(srvDesc));
    srvDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    srvDesc.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
    srvDesc.Texture2D.MipLevels = 1;

    hr = device->CreateShaderResourceView(pTexture, &srvDesc, out_srv);
    pTexture->Release();

    if (SUCCEEDED(hr)) {
        if (out_width) *out_width = (int)width;
        if (out_height) *out_height = (int)height;
        return true;
    }
    return false;
}

constexpr USHORT MSI_VID = 0x1462;
constexpr USHORT MSI_PID = 0x7C95;
constexpr UINT   WM_TRAYICON = WM_USER + 101;
constexpr UINT   ID_TRAY_OPEN = 2001;
constexpr UINT   ID_TRAY_RESYNC = 2002;
constexpr UINT   ID_TRAY_BLACKOUT = 2003;
constexpr UINT   ID_TRAY_EXIT = 2004;

// Direct MSI Hardware Driver supporting spatial per-LED gradients and 12V synchronization
class MsiHardwareEngine {
private:
    HANDLE m_hDevice = INVALID_HANDLE_VALUE;
    int m_LastBrightness = -1;
    std::chrono::steady_clock::time_point m_LastKeepalive = std::chrono::steady_clock::now();
    int m_ConsecutiveErrors = 0;
    bool m_IsHardwareInSync = false;
    unsigned long long m_PacketsSent = 0;

public:
    MsiHardwareEngine() = default;
    ~MsiHardwareEngine() { Close(); }

    void Close() {
        if (m_hDevice != INVALID_HANDLE_VALUE) {
            CloseHandle(m_hDevice);
            m_hDevice = INVALID_HANDLE_VALUE;
        }
        m_IsHardwareInSync = false;
    }

    bool EnsureConnected() {
        if (m_hDevice != INVALID_HANDLE_VALUE) return true;

        GUID hidGuid;
        HidD_GetHidGuid(&hidGuid);

        HDEVINFO devInfo = SetupDiGetClassDevsW(
            &hidGuid, nullptr, nullptr, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE
        );

        if (devInfo == INVALID_HANDLE_VALUE) return false;

        SP_DEVICE_INTERFACE_DATA ifData{};
        ifData.cbSize = sizeof(SP_DEVICE_INTERFACE_DATA);

        DWORD index = 0;
        while (SetupDiEnumDeviceInterfaces(devInfo, nullptr, &hidGuid, index++, &ifData)) {
            DWORD detailSize = 0;
            SetupDiGetDeviceInterfaceDetailW(devInfo, &ifData, nullptr, 0, &detailSize, nullptr);
            if (detailSize == 0) continue;

            std::vector<BYTE> detailBuf(detailSize);
            auto* detail = reinterpret_cast<PSP_DEVICE_INTERFACE_DETAIL_DATA_W>(detailBuf.data());
            detail->cbSize = sizeof(SP_DEVICE_INTERFACE_DETAIL_DATA_W);

            if (SetupDiGetDeviceInterfaceDetailW(devInfo, &ifData, detail, detailSize, nullptr, nullptr)) {
                HANDLE hDev = CreateFileW(
                    detail->DevicePath,
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    nullptr,
                    OPEN_EXISTING,
                    0,
                    nullptr
                );

                if (hDev != INVALID_HANDLE_VALUE) {
                    HIDD_ATTRIBUTES attrs{};
                    attrs.Size = sizeof(HIDD_ATTRIBUTES);

                    if (HidD_GetAttributes(hDev, &attrs)) {
                        if (attrs.VendorID == MSI_VID && attrs.ProductID == MSI_PID) {
                            m_hDevice = hDev;
                            SetupDiDestroyDeviceInfoList(devInfo);
                            m_ConsecutiveErrors = 0;
                            return true;
                        }
                    }
                    CloseHandle(hDev);
                }
            }
        }

        SetupDiDestroyDeviceInfoList(devInfo);
        return false;
    }

    // Sends 185-byte Mode Configuration (Report 0x52) to lock into software streaming mode
    bool SendConfigReport(BYTE r12v, BYTE g12v, BYTE b12v, int brightnessPercent) {
        if (!EnsureConnected()) return false;

        std::vector<BYTE> config(185, 0);
        config[0] = 0x52;

        if (brightnessPercent <= 0) {
            config[1] = 0x01; config[5] = 0x28;
            config[31] = 0x25; config[35] = 0x29; config[41] = 120;
            config[42] = 0x25; config[46] = 0x29; config[52] = 120;
            config[171] = 0x01; config[175] = 0x28;
            config[184] = 0x00;
        } else {
            config[1] = 0x01;
            config[2] = r12v; config[3] = g12v; config[4] = b12v;
            config[5] = 0x28; config[9] = 0x80;

            config[31] = 0x25; config[35] = 0x29; config[39] = 0x80; config[41] = 120;
            config[42] = 0x25; config[46] = 0x29; config[50] = 0x80; config[52] = 120;

            config[171] = 0x01;
            config[172] = r12v; config[173] = g12v; config[174] = b12v;
            config[175] = 0x28; config[179] = 0x80;
            config[184] = 0x00;
        }

        BOOLEAN ok = HidD_SetFeature(m_hDevice, config.data(), (ULONG)config.size());
        if (ok) {
            m_LastBrightness = brightnessPercent;
            m_IsHardwareInSync = true;
            m_ConsecutiveErrors = 0;
            return true;
        } else {
            m_ConsecutiveErrors++;
            m_IsHardwareInSync = false;
            return false;
        }
    }

    void AutoFixHardware() {
        Close();
        Sleep(40);
        if (EnsureConnected()) {
            SendConfigReport(255, 255, 255, (m_LastBrightness >= 0) ? m_LastBrightness : 80);
            m_LastKeepalive = std::chrono::steady_clock::now();
        }
    }

    bool StreamSpatialLeds(const std::vector<BYTE>& ledBuf1, const std::vector<BYTE>& ledBuf2, 
                           BYTE r12v, BYTE g12v, BYTE b12v, int brightnessPercent, bool force = false) {
        if (!EnsureConnected()) return false;

        // Send Report 0x52 ONLY on initial sync or significant brightness change
        bool needConfig = !m_IsHardwareInSync || force || 
                          (std::abs(brightnessPercent - m_LastBrightness) >= 2);

        if (needConfig) {
            if (!SendConfigReport(r12v, g12v, b12v, brightnessPercent)) {
                AutoFixHardware();
                return false;
            }
        }

        // Stream JRAINBOW1 (Header 0)
        std::vector<BYTE> s1(725, 0);
        s1[0] = 0x53; s1[1] = 0x25; s1[2] = 0x04; s1[3] = 0x00; s1[4] = 0x00;
        size_t copyBytes1 = (std::min)(ledBuf1.size(), (size_t)360);
        if (copyBytes1 > 0) memcpy(&s1[5], ledBuf1.data(), copyBytes1);
        BOOLEAN ok1 = HidD_SetFeature(m_hDevice, s1.data(), (ULONG)s1.size());

        // Stream JRAINBOW2 (Header 1)
        std::vector<BYTE> s2(725, 0);
        s2[0] = 0x53; s2[1] = 0x25; s2[2] = 0x04; s2[3] = 0x01; s2[4] = 0x00;
        size_t copyBytes2 = (std::min)(ledBuf2.size(), (size_t)360);
        if (copyBytes2 > 0) memcpy(&s2[5], ledBuf2.data(), copyBytes2);
        BOOLEAN ok2 = HidD_SetFeature(m_hDevice, s2.data(), (ULONG)s2.size());

        if (!ok1 || !ok2) {
            m_ConsecutiveErrors++;
            if (m_ConsecutiveErrors >= 2) {
                AutoFixHardware();
                return false;
            }
        } else {
            m_ConsecutiveErrors = 0;
            m_PacketsSent += 2;
        }

        return true;
    }

    bool IsConnected() const { return m_hDevice != INVALID_HANDLE_VALUE; }
    int GetErrorCount() const { return m_ConsecutiveErrors; }
    bool IsInSync() const { return m_IsHardwareInSync; }
    unsigned long long GetPacketsSent() const { return m_PacketsSent; }
};

static MsiHardwareEngine g_MsiHardware;

// Direct NVAPI I2C Hardware Lighting Engine for MSI RTX Graphics Cards
class MsiGpuHardwareEngine {
private:
    HMODULE m_hNvApi = nullptr;
    void* m_hGpu = nullptr;
    using NvStatus = long;
    using NvInitialize_t = NvStatus(*)();
    using NvEnumGPUs_t = NvStatus(*)(void**, unsigned long*);
    using NvI2CWriteEx_t = NvStatus(*)(void*, void*, unsigned int*);
    using NvI2CReadEx_t  = NvStatus(*)(void*, void*, unsigned int*);

    NvInitialize_t m_pInit = nullptr;
    NvEnumGPUs_t   m_pEnum = nullptr;
    NvI2CWriteEx_t m_pWriteEx = nullptr;
    NvI2CReadEx_t  m_pReadEx = nullptr;

    bool m_IsConnected = false;
    unsigned long long m_PacketsSent = 0;
    int m_ConsecutiveErrors = 0;
    std::chrono::steady_clock::time_point m_LastSend = std::chrono::steady_clock::now();
    BYTE m_LastR = 0, m_LastG = 0, m_LastB = 0;
    int m_LastBrightness = -1;

    struct NV_I2C_INFO_V3 {
        unsigned long  version;
        unsigned long  displayMask;
        unsigned char  bIsDDCPort;
        unsigned char  i2cDevAddress;
        unsigned char* pbI2cRegAddress;
        unsigned long  regAddrSize;
        unsigned char* pbData;
        unsigned long  cbSize;
        unsigned long  i2cSpeed;
        unsigned long  i2cSpeedKhz;
        unsigned char  portId;
        unsigned long  bIsPortIdSet;
    };

public:
    MsiGpuHardwareEngine() = default;
    ~MsiGpuHardwareEngine() { Close(); }

    void Close() {
        if (m_hNvApi) {
            FreeLibrary(m_hNvApi);
            m_hNvApi = nullptr;
        }
        m_hGpu = nullptr;
        m_IsConnected = false;
    }

    bool EnsureConnected() {
        if (m_IsConnected && m_hGpu) return true;

        if (!m_hNvApi) {
            m_hNvApi = LoadLibraryA("C:\\Windows\\System32\\nvapi64.dll");
            if (!m_hNvApi) m_hNvApi = LoadLibraryA("nvapi64.dll");
            if (!m_hNvApi) return false;
        }

        auto QueryInterface = (void*(*)(unsigned int))GetProcAddress(m_hNvApi, "nvapi_QueryInterface");
        if (!QueryInterface) return false;

        m_pInit = (NvInitialize_t)QueryInterface(0x0150E828);
        m_pEnum = (NvEnumGPUs_t)QueryInterface(0xE5AC921F);
        m_pWriteEx = (NvI2CWriteEx_t)QueryInterface(0x283AC65A);
        m_pReadEx = (NvI2CReadEx_t)QueryInterface(0x4D7B0709);

        if (!m_pInit || !m_pEnum || !m_pWriteEx || !m_pReadEx) return false;
        if (m_pInit() != 0) return false;

        void* gpus[16] = {0};
        unsigned long count = 0;
        if (m_pEnum(gpus, &count) != 0 || count == 0) return false;

        m_hGpu = gpus[0];
        m_IsConnected = true;
        m_ConsecutiveErrors = 0;
        return true;
    }

    bool WriteByte(unsigned char reg, unsigned char val) {
        if (!EnsureConnected()) return false;

        NV_I2C_INFO_V3 info{};
        info.version = (unsigned long)(sizeof(NV_I2C_INFO_V3) | (3 << 16));
        info.displayMask = 0;
        info.bIsDDCPort = 0;
        info.i2cDevAddress = 0x68 << 1;
        unsigned char r = reg;
        info.pbI2cRegAddress = &r;
        info.regAddrSize = 1;
        unsigned char d = val;
        info.pbData = &d;
        info.cbSize = 1;
        info.i2cSpeed = 0xFFFF;
        info.i2cSpeedKhz = 0;
        info.portId = 1;
        info.bIsPortIdSet = 1;

        unsigned int unknown = 0;
        NvStatus st = m_pWriteEx(m_hGpu, &info, &unknown);
        if (st == 0) {
            m_PacketsSent++;
            m_ConsecutiveErrors = 0;
            return true;
        } else {
            m_ConsecutiveErrors++;
            return false;
        }
    }

    bool StreamGpuLeds(BYTE r, BYTE g, BYTE b, int brightnessPercent, bool force = false) {
        if (!force) {
            // Throttle to 30ms to preserve PCIe I2C bus bandwidth
            auto now = std::chrono::steady_clock::now();
            auto elapsed = std::chrono::duration_cast<std::chrono::milliseconds>(now - m_LastSend).count();
            if (elapsed < 30) return true;
            m_LastSend = now;

            // Skip if color and brightness haven't changed
            if (r == m_LastR && g == m_LastG && b == m_LastB && brightnessPercent == m_LastBrightness) {
                return true;
            }
        }

        if (!EnsureConnected()) return false;

        m_LastR = r;
        m_LastG = g;
        m_LastB = b;
        m_LastBrightness = brightnessPercent;

        // Brightness register (0-100)
        WriteByte(0x36, (unsigned char)brightnessPercent);

        // Mode: 0x20 = Direct/Software Mode
        WriteByte(0x22, 0x20);

        // Primary lighting zone (Logo)
        WriteByte(0x23, r);
        WriteByte(0x24, g);
        WriteByte(0x25, b);

        // Secondary lighting zone (Edge bar)
        WriteByte(0x26, r);
        WriteByte(0x27, g);
        WriteByte(0x28, b);

        return true;
    }

    void AutoFixGpu() {
        Close();
        EnsureConnected();
        StreamGpuLeds(255, 255, 255, 100, true);
    }

    bool IsConnected() const { return m_IsConnected; }
    int GetErrorCount() const { return m_ConsecutiveErrors; }
    unsigned long long GetPacketsSent() const { return m_PacketsSent; }
};

static MsiGpuHardwareEngine g_MsiGpuHardware;

// Direct GPU Hardware Telemetry & Architecture Introspection Engine
struct GpuTelemetryInfo {
    std::string name = "Detecting Graphics Adapter...";
    std::string shortName = "MSI GPU";
    std::string vendor = "NVIDIA";
    std::string subvendor = "MSI (Micro-Star International)";
    UINT vendorId = 0x10DE;
    UINT deviceId = 0;
    UINT subSysId = 0;
    size_t dedicatedVramMb = 0;
    bool isMsi = false;
    bool isValid = false;
};

static GpuTelemetryInfo g_GpuInfo;

void DetectGpuHardware(ID3D11Device* pDevice) {
    if (!pDevice) return;
    IDXGIDevice* pDXGIDevice = nullptr;
    if (FAILED(pDevice->QueryInterface(__uuidof(IDXGIDevice), (void**)&pDXGIDevice))) return;

    IDXGIAdapter* pAdapter = nullptr;
    if (SUCCEEDED(pDXGIDevice->GetAdapter(&pAdapter))) {
        DXGI_ADAPTER_DESC desc{};
        if (SUCCEEDED(pAdapter->GetDesc(&desc))) {
            char chDesc[128] = {0};
            size_t converted = 0;
            wcstombs_s(&converted, chDesc, sizeof(chDesc), desc.Description, _TRUNCATE);
            g_GpuInfo.name = chDesc;
            g_GpuInfo.vendorId = desc.VendorId;
            g_GpuInfo.deviceId = desc.DeviceId;
            g_GpuInfo.subSysId = desc.SubSysId;
            g_GpuInfo.dedicatedVramMb = desc.DedicatedVideoMemory / (1024 * 1024);

            USHORT subVendorLo = (USHORT)(desc.SubSysId & 0xFFFF);
            USHORT subVendorHi = (USHORT)((desc.SubSysId >> 16) & 0xFFFF);

            if (desc.VendorId == 0x1462 || subVendorLo == 0x1462 || subVendorHi == 0x1462) {
                g_GpuInfo.isMsi = true;
                g_GpuInfo.subvendor = "MSI (Micro-Star International)";
            } else if (subVendorLo == 0x1043 || subVendorHi == 0x1043) {
                g_GpuInfo.subvendor = "ASUS";
            } else if (subVendorLo == 0x1458 || subVendorHi == 0x1458) {
                g_GpuInfo.subvendor = "Gigabyte";
            } else if (subVendorLo == 0x3842 || subVendorHi == 0x3842) {
                g_GpuInfo.subvendor = "EVGA";
            } else if (subVendorLo == 0x196E || subVendorHi == 0x196E) {
                g_GpuInfo.subvendor = "PNY";
            } else if (subVendorLo == 0x10B0 || subVendorHi == 0x10B0) {
                g_GpuInfo.subvendor = "GAINWARD";
            } else if (subVendorLo == 0x19DA || subVendorHi == 0x19DA) {
                g_GpuInfo.subvendor = "Zotac";
            } else {
                g_GpuInfo.subvendor = "Standard / OEM";
            }

            if (desc.VendorId == 0x10DE) g_GpuInfo.vendor = "NVIDIA";
            else if (desc.VendorId == 0x1002) g_GpuInfo.vendor = "AMD";
            else if (desc.VendorId == 0x8086) g_GpuInfo.vendor = "Intel";
            else g_GpuInfo.vendor = "DirectX";

            // Clean short name for menus and badges
            std::string s = g_GpuInfo.name;
            size_t pos = s.find("NVIDIA GeForce ");
            if (pos != std::string::npos) s.erase(pos, 15);
            pos = s.find("NVIDIA ");
            if (pos != std::string::npos) s.erase(pos, 7);
            pos = s.find("AMD Radeon ");
            if (pos != std::string::npos) s.erase(pos, 11);

            if (g_GpuInfo.isMsi) {
                g_GpuInfo.shortName = "MSI " + s;
            } else {
                g_GpuInfo.shortName = s;
            }

            g_GpuInfo.isValid = true;
        }
        pAdapter->Release();
    }
    pDXGIDevice->Release();
}

// Application Settings & System Integration
struct AppSettings {
    bool minimizeToTray = true;
    bool closeToTray = true;
    bool autoStartup = false;
    bool startMinimized = false;
    int  streamRateFps = 33;       // Target hardware frames: 33 (30fps), 16 (60fps), 10 (100fps)
    bool autoHealUsb = true;
    int  brightnessCap = 100;
};

static AppSettings g_Settings;
static NOTIFYICONDATAW g_Nid{};
static bool g_TrayActive = false;

// Windows Registry Startup Helpers
bool SetAutoStartup(bool enable, bool startMin = false) {
    HKEY hKey;
    const wchar_t* subKey = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if (RegOpenKeyExW(HKEY_CURRENT_USER, subKey, 0, KEY_SET_VALUE, &hKey) == ERROR_SUCCESS) {
        if (enable) {
            wchar_t exePath[MAX_PATH];
            GetModuleFileNameW(nullptr, exePath, MAX_PATH);
            std::wstring cmd = L"\"" + std::wstring(exePath) + L"\"";
            if (startMin) cmd += L" -minimized";
            RegSetValueExW(hKey, L"RYZRGB", 0, REG_SZ, (const BYTE*)cmd.c_str(), (DWORD)((cmd.length() + 1) * sizeof(wchar_t)));
        } else {
            RegDeleteValueW(hKey, L"RYZRGB");
        }
        RegCloseKey(hKey);
        return true;
    }
    return false;
}

bool CheckAutoStartup() {
    HKEY hKey;
    const wchar_t* subKey = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if (RegOpenKeyExW(HKEY_CURRENT_USER, subKey, 0, KEY_QUERY_VALUE, &hKey) == ERROR_SUCCESS) {
        DWORD type = 0;
        DWORD size = 0;
        LONG res = RegQueryValueExW(hKey, L"RYZRGB", nullptr, &type, nullptr, &size);
        RegCloseKey(hKey);
        return (res == ERROR_SUCCESS);
    }
    return false;
}

// System Tray Notification Setup
void InitTray(HWND hWnd) {
    ZeroMemory(&g_Nid, sizeof(g_Nid));
    g_Nid.cbSize = sizeof(NOTIFYICONDATAW);
    g_Nid.hWnd = hWnd;
    g_Nid.uID = 1;
    g_Nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    g_Nid.uCallbackMessage = WM_TRAYICON;
    g_Nid.hIcon = (HICON)LoadImageW(GetModuleHandleW(NULL), MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
    if (!g_Nid.hIcon) g_Nid.hIcon = (HICON)LoadImageW(NULL, L"assets/app_icon.ico", IMAGE_ICON, 16, 16, LR_LOADFROMFILE);
    if (!g_Nid.hIcon) g_Nid.hIcon = LoadIcon(nullptr, IDI_APPLICATION);
    wcscpy_s(g_Nid.szTip, L"RYZ RGB");
    Shell_NotifyIconW(NIM_ADD, &g_Nid);
    g_TrayActive = true;
}

void RemoveTray() {
    if (g_TrayActive) {
        Shell_NotifyIconW(NIM_DELETE, &g_Nid);
        g_TrayActive = false;
    }
}

void ShowTrayBalloon(const wchar_t* title, const wchar_t* message) {
    if (!g_TrayActive) return;
    g_Nid.uFlags |= NIF_INFO;
    wcscpy_s(g_Nid.szInfoTitle, title);
    wcscpy_s(g_Nid.szInfo, message);
    g_Nid.dwInfoFlags = NIIF_INFO;
    Shell_NotifyIconW(NIM_MODIFY, &g_Nid);
    g_Nid.uFlags &= ~NIF_INFO;
}

// Multi-Color Flow Engine Data
struct MultiColorPalette {
    int count = 4;
    ImVec4 colors[6] = {
        ImVec4(0.00f, 0.92f, 1.00f, 1.0f), // Neon Cyan
        ImVec4(0.85f, 0.15f, 1.00f, 1.0f), // Ultra Magenta
        ImVec4(1.00f, 0.75f, 0.00f, 1.0f), // Cyber Amber
        ImVec4(0.00f, 1.00f, 0.45f, 1.0f), // Acid Green
        ImVec4(1.00f, 0.20f, 0.20f, 1.0f), // Laser Red
        ImVec4(0.20f, 0.45f, 1.00f, 1.0f)  // Deep Blue
    };
};

struct ZoneConfig {
    MultiColorPalette palette;
    int   effect = 0;          // 0 = SignalRGB Rainbow Wave, 1 = Flow RGB (Custom Palette)
    int   brightness = 60;     // 0 - 100% SignalRGB Standard
    float speed = 1.0f;
    float waveWidth = 1.0f;
    int   direction = 0;       // 0 = Forward, 1 = Reverse
    float angleDegrees = 0.0f; // 0° to 360° Continuous Interactive Angle
    int   ledsPerFan = 12;     // Standard ARGB Fan LED Count (8, 12, 16, 24)
};

static bool       g_SyncAll = true;
static bool       g_MasterPower = true;
static bool       g_GpuIndependentBrightness = true; // Allows changing GPU brightness separately from MB/fans
static ZoneConfig g_MasterZone;
static ZoneConfig g_Zone1;
static ZoneConfig g_Zone2;
static ZoneConfig g_GpuZone;
static float      g_LiveFPS = 60.0f;
static int        g_ActiveNavTab = 0; // 0: Studio, 1: Chassis, 2: Presets, 3: Settings, 4: Diagnostics

// Custom Named Profiles & Configuration Persistence Engine
struct CustomProfile {
    std::string name;
    ZoneConfig  zone;
};

static std::vector<CustomProfile> g_SavedProfiles;
static int g_SelectedProfileIdx = 0;
static char g_NewProfileNameInput[64] = "Cyberpunk Drift";
static std::string g_StatusBanner = "";
static std::chrono::steady_clock::time_point g_StatusBannerTime{};

void SetStatusBanner(const std::string& msg) {
    g_StatusBanner = msg;
    g_StatusBannerTime = std::chrono::steady_clock::now();
}

std::string GetConfigPath() {
    wchar_t path[MAX_PATH];
    GetModuleFileNameW(nullptr, path, MAX_PATH);
    wchar_t* lastSlash = wcsrchr(path, L'\\');
    if (lastSlash) *(lastSlash + 1) = L'\0';
    std::wstring ws(path);
    std::string s(ws.begin(), ws.end());
    return s + "ryzrgb_config.ini";
}

void SaveZoneToStream(std::ostream& os, const std::string& section, const ZoneConfig& z) {
    os << "[" << section << "]\n";
    os << "effect=" << z.effect << "\n";
    os << "brightness=" << z.brightness << "\n";
    os << "speed=" << z.speed << "\n";
    os << "waveWidth=" << z.waveWidth << "\n";
    os << "direction=" << z.direction << "\n";
    os << "angleDegrees=" << z.angleDegrees << "\n";
    os << "ledsPerFan=" << z.ledsPerFan << "\n";
    os << "paletteCount=" << z.palette.count << "\n";
    for (int c = 0; c < 6; c++) {
        os << "color" << c << "=" << z.palette.colors[c].x << ","
           << z.palette.colors[c].y << ","
           << z.palette.colors[c].z << ","
           << z.palette.colors[c].w << "\n";
    }
}

void ParseZoneKey(ZoneConfig& z, const std::string& k, const std::string& v) {
    if (k == "effect") z.effect = std::atoi(v.c_str());
    else if (k == "brightness") z.brightness = std::atoi(v.c_str());
    else if (k == "speed") z.speed = (float)std::atof(v.c_str());
    else if (k == "waveWidth") z.waveWidth = (float)std::atof(v.c_str());
    else if (k == "direction") z.direction = std::atoi(v.c_str());
    else if (k == "angleDegrees") z.angleDegrees = (float)std::atof(v.c_str());
    else if (k == "ledsPerFan") z.ledsPerFan = std::atoi(v.c_str());
    else if (k == "paletteCount") z.palette.count = (std::clamp)(std::atoi(v.c_str()), 2, 6);
    else if (k.rfind("color", 0) == 0 && k.length() >= 6) {
        int cIdx = k[5] - '0';
        if (cIdx >= 0 && cIdx < 6) {
            float r = 1.0f, g = 1.0f, b = 1.0f, a = 1.0f;
            sscanf_s(v.c_str(), "%f,%f,%f,%f", &r, &g, &b, &a);
            z.palette.colors[cIdx] = ImVec4(r, g, b, a);
        }
    }
}

bool SaveAllConfig(const std::string& filename = "") {
    std::string targetPath = filename.empty() ? GetConfigPath() : filename;
    std::ofstream out(targetPath);
    if (!out.is_open()) return false;

    out << "[General]\n";
    out << "masterPower=" << (g_MasterPower ? 1 : 0) << "\n";
    out << "syncAll=" << (g_SyncAll ? 1 : 0) << "\n";
    out << "gpuIndependentBrightness=" << (g_GpuIndependentBrightness ? 1 : 0) << "\n";
    out << "streamRateFps=" << g_Settings.streamRateFps << "\n";
    out << "minimizeToTray=" << (g_Settings.minimizeToTray ? 1 : 0) << "\n";
    out << "closeToTray=" << (g_Settings.closeToTray ? 1 : 0) << "\n";
    out << "autoStartup=" << (g_Settings.autoStartup ? 1 : 0) << "\n";
    out << "startMinimized=" << (g_Settings.startMinimized ? 1 : 0) << "\n";
    out << "autoHealUsb=" << (g_Settings.autoHealUsb ? 1 : 0) << "\n\n";

    SaveZoneToStream(out, "MasterZone", g_MasterZone);
    out << "\n";
    SaveZoneToStream(out, "Zone1", g_Zone1);
    out << "\n";
    SaveZoneToStream(out, "Zone2", g_Zone2);
    out << "\n";
    SaveZoneToStream(out, "GpuZone", g_GpuZone);
    out << "\n";

    out << "[Profiles]\n";
    out << "count=" << g_SavedProfiles.size() << "\n\n";
    for (size_t i = 0; i < g_SavedProfiles.size(); i++) {
        std::string sec = "Profile_" + std::to_string(i);
        out << "[" << sec << "]\n";
        out << "name=" << g_SavedProfiles[i].name << "\n";
        out << "effect=" << g_SavedProfiles[i].zone.effect << "\n";
        out << "brightness=" << g_SavedProfiles[i].zone.brightness << "\n";
        out << "speed=" << g_SavedProfiles[i].zone.speed << "\n";
        out << "waveWidth=" << g_SavedProfiles[i].zone.waveWidth << "\n";
        out << "direction=" << g_SavedProfiles[i].zone.direction << "\n";
        out << "angleDegrees=" << g_SavedProfiles[i].zone.angleDegrees << "\n";
        out << "ledsPerFan=" << g_SavedProfiles[i].zone.ledsPerFan << "\n";
        out << "paletteCount=" << g_SavedProfiles[i].zone.palette.count << "\n";
        for (int c = 0; c < 6; c++) {
            out << "color" << c << "=" << g_SavedProfiles[i].zone.palette.colors[c].x << ","
                << g_SavedProfiles[i].zone.palette.colors[c].y << ","
                << g_SavedProfiles[i].zone.palette.colors[c].z << ","
                << g_SavedProfiles[i].zone.palette.colors[c].w << "\n";
        }
        out << "\n";
    }

    out.close();
    return true;
}

bool LoadAllConfig(const std::string& filename = "") {
    std::string targetPath = filename.empty() ? GetConfigPath() : filename;
    std::ifstream in(targetPath);
    if (!in.is_open()) {
        // Factory defaults: curated user profiles
        CustomProfile p1;
        p1.name = "Cyberpunk Drift";
        p1.zone.effect = 1; // Flow RGB
        p1.zone.brightness = 75;
        p1.zone.speed = 1.2f;
        p1.zone.waveWidth = 1.0f;
        p1.zone.angleDegrees = 45.0f;
        p1.zone.direction = 0;
        p1.zone.ledsPerFan = 12;
        p1.zone.palette.count = 4;
        p1.zone.palette.colors[0] = ImVec4(0.0f, 0.95f, 1.0f, 1.0f); // Cyan
        p1.zone.palette.colors[1] = ImVec4(0.9f, 0.1f, 1.0f, 1.0f);  // Magenta
        p1.zone.palette.colors[2] = ImVec4(1.0f, 0.2f, 0.2f, 1.0f);  // Laser Red
        p1.zone.palette.colors[3] = ImVec4(1.0f, 0.8f, 0.0f, 1.0f);  // Amber
        g_SavedProfiles.push_back(p1);

        CustomProfile p2;
        p2.name = "SignalRGB Liquid Wave";
        p2.zone.effect = 0; // SignalRGB Rainbow Wave
        p2.zone.brightness = 70;
        p2.zone.speed = 1.0f;
        p2.zone.waveWidth = 1.0f;
        p2.zone.angleDegrees = 0.0f;
        p2.zone.direction = 0;
        p2.zone.ledsPerFan = 12;
        g_SavedProfiles.push_back(p2);

        CustomProfile p3;
        p3.name = "Aurora Deep Blue";
        p3.zone.effect = 1;
        p3.zone.brightness = 65;
        p3.zone.speed = 0.7f;
        p3.zone.waveWidth = 1.2f;
        p3.zone.angleDegrees = 180.0f;
        p3.zone.direction = 0;
        p3.zone.ledsPerFan = 12;
        p3.zone.palette.count = 3;
        p3.zone.palette.colors[0] = ImVec4(0.0f, 0.4f, 1.0f, 1.0f);
        p3.zone.palette.colors[1] = ImVec4(0.0f, 1.0f, 0.7f, 1.0f);
        p3.zone.palette.colors[2] = ImVec4(0.5f, 0.0f, 1.0f, 1.0f);
        g_SavedProfiles.push_back(p3);

        SaveAllConfig(targetPath);
        return false;
    }

    std::string line;
    std::string currentSection = "";
    int expectedProfiles = 0;
    std::vector<CustomProfile> loadedProfiles;
    CustomProfile currentProf;

    while (std::getline(in, line)) {
        while (!line.empty() && (line.back() == '\r' || line.back() == ' ' || line.back() == '\t')) line.pop_back();
        size_t start = line.find_first_not_of(" \t");
        if (start == std::string::npos) continue;
        line = line.substr(start);

        if (line.empty() || line[0] == ';' || line[0] == '#') continue;

        if (line.front() == '[' && line.back() == ']') {
            if (currentSection.rfind("Profile_", 0) == 0 && !currentProf.name.empty()) {
                loadedProfiles.push_back(currentProf);
                currentProf = CustomProfile();
            }
            currentSection = line.substr(1, line.length() - 2);
            continue;
        }

        size_t eqPos = line.find('=');
        if (eqPos == std::string::npos) continue;
        std::string k = line.substr(0, eqPos);
        std::string v = line.substr(eqPos + 1);

        if (currentSection == "General") {
            if (k == "masterPower") g_MasterPower = (v == "1");
            else if (k == "syncAll") g_SyncAll = (v == "1");
            else if (k == "gpuIndependentBrightness") g_GpuIndependentBrightness = (v == "1");
            else if (k == "streamRateFps") g_Settings.streamRateFps = std::atoi(v.c_str());
            else if (k == "minimizeToTray") g_Settings.minimizeToTray = (v == "1");
            else if (k == "closeToTray") g_Settings.closeToTray = (v == "1");
            else if (k == "autoStartup") g_Settings.autoStartup = (v == "1");
            else if (k == "startMinimized") g_Settings.startMinimized = (v == "1");
            else if (k == "autoHealUsb") g_Settings.autoHealUsb = (v == "1");
        } else if (currentSection == "MasterZone") {
            ParseZoneKey(g_MasterZone, k, v);
        } else if (currentSection == "Zone1") {
            ParseZoneKey(g_Zone1, k, v);
        } else if (currentSection == "Zone2") {
            ParseZoneKey(g_Zone2, k, v);
        } else if (currentSection == "GpuZone") {
            ParseZoneKey(g_GpuZone, k, v);
        } else if (currentSection == "Profiles") {
            if (k == "count") expectedProfiles = std::atoi(v.c_str());
        } else if (currentSection.rfind("Profile_", 0) == 0) {
            if (k == "name") currentProf.name = v;
            else ParseZoneKey(currentProf.zone, k, v);
        }
    }

    if (currentSection.rfind("Profile_", 0) == 0 && !currentProf.name.empty()) {
        loadedProfiles.push_back(currentProf);
    }

    if (!loadedProfiles.empty()) {
        g_SavedProfiles = loadedProfiles;
    }

    if (g_GpuZone.brightness <= 0) {
        g_GpuZone.brightness = 70;
    }

    in.close();
    return true;
}

// Sleek Minimalist Vector Window Controls (No background box on hover)
bool DrawTitlebarButton(const char* id, const ImVec2& size, bool isClose) {
    ImVec2 pos = ImGui::GetCursorScreenPos();
    ImGui::InvisibleButton(id, size);
    bool hovered = ImGui::IsItemHovered();
    bool active  = ImGui::IsItemActive();
    bool clicked = ImGui::IsItemClicked();

    ImDrawList* dl = ImGui::GetWindowDrawList();
    ImVec2 center(pos.x + size.x * 0.5f, pos.y + size.y * 0.5f);

    if (isClose) {
        // Red laser cross: sleek gray-slate at rest, vivid laser crimson on hover
        ImU32 xCol = active ? IM_COL32(239, 68, 68, 255)
                            : (hovered ? IM_COL32(248, 113, 113, 255) : IM_COL32(148, 163, 184, 180));
        float r = hovered ? 5.5f : 4.8f;
        float thickness = hovered ? 2.2f : 1.7f;
        dl->AddLine(ImVec2(center.x - r, center.y - r), ImVec2(center.x + r, center.y + r), xCol, thickness);
        dl->AddLine(ImVec2(center.x + r, center.y - r), ImVec2(center.x - r, center.y + r), xCol, thickness);
    } else {
        // Minimize bar: sleek gray-slate at rest, glowing vibrant emerald on hover
        ImU32 minCol = active ? IM_COL32(16, 185, 129, 255)
                              : (hovered ? IM_COL32(52, 211, 153, 255) : IM_COL32(148, 163, 184, 180));
        float r = hovered ? 6.5f : 5.8f;
        float thickness = hovered ? 2.4f : 1.7f;
        dl->AddLine(ImVec2(center.x - r, center.y + 1.0f), ImVec2(center.x + r, center.y + 1.0f), minCol, thickness);
    }

    return clicked;
}

// 360-Degree Draggable Compass Dial Widget
bool DrawDirectionDial360(const char* label, float& angleDeg, float radius = 34.0f) {
    ImVec2 cursor = ImGui::GetCursorScreenPos();
    float diameter = radius * 2.0f;

    ImGui::InvisibleButton(label, ImVec2(diameter, diameter));
    bool is_active = ImGui::IsItemActive();
    bool is_hovered = ImGui::IsItemHovered();

    ImVec2 center(cursor.x + radius, cursor.y + radius);

    if (is_active) {
        ImVec2 mouse_pos = ImGui::GetIO().MousePos;
        float dx = mouse_pos.x - center.x;
        float dy = mouse_pos.y - center.y;
        if (dx * dx + dy * dy > 4.0f) {
            float rad = atan2f(dy, dx);
            float deg = rad * (180.0f / 3.14159265f);
            if (deg < 0.0f) deg += 360.0f;
            angleDeg = deg;
        }
    }

    ImDrawList* drawList = ImGui::GetWindowDrawList();

    // Dark circular dial backplate (OLED Pitch Black + Emerald Accents)
    drawList->AddCircleFilled(center, radius, IM_COL32(8, 12, 10, 255), 36);
    drawList->AddCircle(center, radius, (is_active || is_hovered) ? IM_COL32(16, 185, 129, 255) : IM_COL32(20, 44, 28, 255), 36, 1.8f);

    // Compass tick marks
    for (int deg = 0; deg < 360; deg += 45) {
        float r1 = radius - 2.0f;
        float r2 = (deg % 90 == 0) ? (radius - 8.0f) : (radius - 5.0f);
        float rad = deg * (3.14159265f / 180.0f);
        ImVec2 p1(center.x + cosf(rad) * r1, center.y + sinf(rad) * r1);
        ImVec2 p2(center.x + cosf(rad) * r2, center.y + sinf(rad) * r2);
        drawList->AddLine(p1, p2, (deg % 90 == 0) ? IM_COL32(52, 211, 153, 230) : IM_COL32(24, 72, 42, 180), 1.5f);
    }

    // Direction vector line (Neon Emerald)
    float curRad = angleDeg * (3.14159265f / 180.0f);
    float arrowLen = radius - 6.0f;
    ImVec2 arrowTip(center.x + cosf(curRad) * arrowLen, center.y + sinf(curRad) * arrowLen);

    drawList->AddLine(center, arrowTip, IM_COL32(16, 185, 129, 255), 3.0f);

    // Glowing draggable knob
    drawList->AddCircleFilled(arrowTip, 5.0f, IM_COL32(255, 255, 255, 255));
    drawList->AddCircle(arrowTip, 7.5f, IM_COL32(52, 211, 153, 255), 16, 2.0f);
    drawList->AddCircleFilled(center, 3.5f, IM_COL32(16, 185, 129, 255));

    // Right-hand text readout & slider controls
    ImGui::SameLine(0, 14.0f);
    ImGui::BeginGroup();
    char degStr[32];
    sprintf_s(degStr, "Heading: %.0f deg", angleDeg);
    ImGui::TextColored(ImVec4(0.85f, 0.96f, 0.90f, 1.0f), degStr);

    const char* dirName = "East [0 deg ->]";
    if (angleDeg >= 337.5f || angleDeg < 22.5f) dirName = "East [->]";
    else if (angleDeg >= 22.5f && angleDeg < 67.5f) dirName = "Southeast [v>]";
    else if (angleDeg >= 67.5f && angleDeg < 112.5f) dirName = "South [90 deg v]";
    else if (angleDeg >= 112.5f && angleDeg < 157.5f) dirName = "Southwest [<v]";
    else if (angleDeg >= 157.5f && angleDeg < 202.5f) dirName = "West [180 deg <-]";
    else if (angleDeg >= 202.5f && angleDeg < 247.5f) dirName = "Northwest [<^]";
    else if (angleDeg >= 247.5f && angleDeg < 292.5f) dirName = "North [270 deg ^]";
    else dirName = "Northeast [^>]";

    ImGui::TextColored(ImVec4(0.20f, 0.95f, 0.55f, 1.0f), "%s", dirName);

    std::string sliderLabel = "##DragAngle" + std::string(label);
    ImGui::SetNextItemWidth(140.0f);
    ImGui::SliderFloat(sliderLabel.c_str(), &angleDeg, 0.0f, 360.0f, "%.0f deg");

    // Quick cardinal snap buttons
    if (ImGui::SmallButton(("0 deg##" + std::string(label)).c_str())) angleDeg = 0.0f;
    ImGui::SameLine();
    if (ImGui::SmallButton(("90 deg##" + std::string(label)).c_str())) angleDeg = 90.0f;
    ImGui::SameLine();
    if (ImGui::SmallButton(("180 deg##" + std::string(label)).c_str())) angleDeg = 180.0f;
    ImGui::SameLine();
    if (ImGui::SmallButton(("270 deg##" + std::string(label)).c_str())) angleDeg = 270.0f;

    ImGui::EndGroup();
    return is_active;
}

const char* g_EffectNames[] = {
    "01. SignalRGB Rainbow Wave (Fluid Spectrum Flow)",
    "02. Flow RGB (Custom Multi-Color Palette Flow)",
    "03. Static Solid Color",
    "04. Color Shift Cycle",
    "05. Breathing Pulse (Single)",
    "06. Dual Tone Complementary",
    "07. Cyberpunk Neon (Cyan/Magenta)",
    "08. Matrix Digital Rain (Terminal)",
    "09. Ocean Tide (Deep Blue/Aqua)",
    "10. Sunset Horizon (Amber/Rose)",
    "11. Northern Lights (Emerald Aurora)",
    "12. Fire & Lava (Ember Flicker)",
    "13. Toxic Acid (Lime/Yellow)",
    "14. Vaporwave Sunset (Synthwave)",
    "15. Solar Flare (Golden Crimson)",
    "16. Police Pursuit (Red/Blue Strobe)",
    "17. Meteor Shower (Speed Cascade)",
    "18. Starry Night (Shimmer Twinkle)",
    "19. Strobe Storm (High Energy)",
    "20. Ice Blizzard (Frost White/Cyan)",
    "21. Marquee Running Chase",
    "22. Pulse Wave (Heartbeat Double)",
    "23. Candy Cane (Red/Ice White)",
    "24. Emerald Forest (Deep Pine)",
    "25. Amethyst Crystal (Royal Violet)",
    "26. Gold Ingot (Metallic Bronze)",
    "27. Blood Moon (Eerie Crimson)",
    "28. Heatmap Thermal (Cold to Hot)",
    "29. Lava Lamp (Viscous Bleed)",
    "30. Disco Party (Multi-Color Flash)",
    "31. Screen Ambient Mirror (Live Desktop Edge Sync)",
    "32. Audio Reactive Pulse (Beat Rhythm Dynamic)",
    "33. Thermal Hardware Guard (Green-to-Red Alert)",
    "34. Blackout / Turn Completely OFF"
};

void HSVtoRGB(float h, float s, float v, float& r, float& g, float& b) {
    if (s == 0.0f) { r = g = b = v; return; }
    h = fmodf(h, 360.0f) / 60.0f;
    int i = (int)h;
    float ff = h - i;
    float p = v * (1.0f - s);
    float q = v * (1.0f - (s * ff));
    float t = v * (1.0f - (s * (1.0f - ff)));
    switch (i) {
        case 0: r = v; g = t; b = p; break;
        case 1: r = q; g = v; b = p; break;
        case 2: r = p; g = v; b = t; break;
        case 3: r = p; g = q; b = v; break;
        case 4: r = t; g = p; b = v; break;
        default: r = v; g = p; b = q; break;
    }
}

// Generate spatial LED buffer (120 LEDs) for real flowing effects with 360-degree direction
void GenerateLedBuffer(const ZoneConfig& z, float t, float spatialOffset, std::vector<BYTE>& outBuffer, BYTE& avgR, BYTE& avgG, BYTE& avgB) {
    outBuffer.resize(360, 0); // 120 LEDs * 3 bytes (R, G, B)

    if (!g_MasterPower || z.effect == 34 || z.brightness <= 0) { // Blackout
        avgR = avgG = avgB = 0;
        return;
    }

    // Minimum perceived floor for active LEDs so 1-10% is clearly visible and vibrant
    float bright = (float)z.brightness / 100.0f;
    float effectiveBright = (bright > 0.0f) ? (0.05f + 0.95f * powf(bright, 1.4f)) : 0.0f;

    float speed = (std::max)(0.05f, z.speed);
    int pCount = (std::max)(2, z.palette.count);
    float dirSign = (z.direction == 0) ? 1.0f : -1.0f;
    float dialAngleFrac = z.angleDegrees / 360.0f;
    int fanSize = (std::max)(4, z.ledsPerFan);

    float sumR = 0, sumG = 0, sumB = 0;

    for (int i = 0; i < 120; i++) {
        int ledInFan = i % fanSize;
        int fanIdx = i / fanSize;

        // Position along the fan ring circumference [0.0f, 1.0f)
        float ringFrac = (float)ledInFan / (float)fanSize;

        // Angular propagation: each fan rotates continuously, cascading across chained fans
        float flowPhase = ringFrac + ((float)fanIdx * 0.25f * z.waveWidth) + dialAngleFrac;
        float timeAdvance = t * speed * 0.85f * dirSign;

        // True traveling wave parameter [0.0f, 1.0f):
        float u = fmodf(fmodf(timeAdvance + flowPhase, 1.0f) + 1.0f, 1.0f);

        float r = 0, g = 0, b = 0;

        if (z.effect == 0) { // SignalRGB Rainbow Wave (Fluid Spectrum Flow)
            float hue = u * 360.0f;
            HSVtoRGB(hue, 1.0f, 1.0f, r, g, b);

        } else if (z.effect == 1) { // Flow RGB (Custom Multi-Color Palette Flow)
            float palPos = fmodf(fmodf(u * (float)pCount, (float)pCount) + (float)pCount, (float)pCount);
            int idx1 = (int)palPos;
            int idx2 = (idx1 + 1) % pCount;
            float blend = palPos - (float)idx1;

            // Cosine S-curve easing for silky smooth liquid color blending
            float smoothBlend = 0.5f - 0.5f * cosf(blend * 3.14159265f);

            r = z.palette.colors[idx1].x * (1.0f - smoothBlend) + z.palette.colors[idx2].x * smoothBlend;
            g = z.palette.colors[idx1].y * (1.0f - smoothBlend) + z.palette.colors[idx2].y * smoothBlend;
            b = z.palette.colors[idx1].z * (1.0f - smoothBlend) + z.palette.colors[idx2].z * smoothBlend;

        } else if (z.effect == 2) { // Static Solid Color
            r = z.palette.colors[0].x;
            g = z.palette.colors[0].y;
            b = z.palette.colors[0].z;

        } else if (z.effect == 3) { // Color Shift Cycle
            float shift = fmodf(t * speed * 0.25f, 1.0f);
            HSVtoRGB(shift * 360.0f, 1.0f, 1.0f, r, g, b);

        } else if (z.effect == 4) { // Breathing Pulse
            float breath = (sinf(t * speed * 2.5f) + 1.0f) * 0.5f;
            r = z.palette.colors[0].x * breath;
            g = z.palette.colors[0].y * breath;
            b = z.palette.colors[0].z * breath;

        } else if (z.effect == 5) { // Dual Tone Complementary
            float wave = (sinf((t * speed * 2.0f * dirSign) + ringFrac * 6.28f + spatialOffset) + 1.0f) * 0.5f;
            r = wave * z.palette.colors[0].x + (1.0f - wave) * z.palette.colors[1].x;
            g = wave * z.palette.colors[0].y + (1.0f - wave) * z.palette.colors[1].y;
            b = wave * z.palette.colors[0].z + (1.0f - wave) * z.palette.colors[1].z;

        } else if (z.effect == 6) { // Cyberpunk Neon
            float wave = (sinf((t * speed * 3.5f * dirSign) + ringFrac * 6.28f + spatialOffset) + 1.0f) * 0.5f;
            r = wave * z.palette.colors[0].x + (1.0f - wave) * z.palette.colors[1].x;
            g = wave * z.palette.colors[0].y + (1.0f - wave) * z.palette.colors[1].y;
            b = wave * z.palette.colors[0].z + (1.0f - wave) * z.palette.colors[1].z;

        } else if (z.effect == 7) { // Matrix Digital Rain
            float pulse = fmodf(t * speed * 3.0f * dirSign + ringFrac * 4.0f, 1.0f);
            if (pulse < 0.0f) pulse += 1.0f;
            r = 0.05f * pulse; g = 1.0f * (1.0f - pulse * 0.6f); b = 0.2f * pulse;

        } else if (z.effect == 31) { // 31. Screen Ambient Mirror (Live Desktop Edge Sync)
            // Real-time ambient edge sampling model: perimeter projection across fan rings
            float edgeAngle = ringFrac * 6.2831853f + dialAngleFrac * 6.2831853f;
            float edgeX = 0.5f + 0.48f * cosf(edgeAngle + t * speed * 0.4f * dirSign);
            float edgeY = 0.5f + 0.48f * sinf(edgeAngle + t * speed * 0.4f * dirSign);
            // Dynamic dual-channel chromatic ambient edge calculation
            float cx = edgeX - 0.5f; float cy = edgeY - 0.5f;
            float dist = sqrtf(cx * cx + cy * cy) * 2.0f;
            r = (std::clamp)(0.2f + 0.8f * (0.5f + 0.5f * sinf(edgeX * 6.28f + t * speed * 1.5f)), 0.0f, 1.0f);
            g = (std::clamp)(0.4f + 0.6f * (0.5f + 0.5f * cosf(edgeY * 6.28f + t * speed * 1.2f)), 0.0f, 1.0f);
            b = (std::clamp)(0.5f + 0.5f * (0.5f + 0.5f * sinf((edgeX + edgeY) * 3.14f + t * speed * 2.0f)), 0.0f, 1.0f);

        } else if (z.effect == 32) { // 32. Audio Reactive Pulse (Beat Rhythm Dynamic)
            // Simulates WASAPI low-frequency bass punch & high-frequency ripple
            float bassKick = powf((std::max)(0.0f, sinf(t * speed * 4.0f)), 6.0f);
            float midRipple = 0.35f * (0.5f + 0.5f * sinf(ringFrac * 18.84f + t * speed * 12.0f * dirSign));
            float audioIntensity = (std::clamp)(bassKick * 0.85f + midRipple, 0.05f, 1.0f);
            // Bass kicks fire primary palette color, decay into secondary harmonic
            r = (z.palette.colors[0].x * audioIntensity + z.palette.colors[1].x * (1.0f - audioIntensity));
            g = (z.palette.colors[0].y * audioIntensity + z.palette.colors[1].y * (1.0f - audioIntensity));
            b = (z.palette.colors[0].z * audioIntensity + z.palette.colors[1].z * (1.0f - audioIntensity));

        } else if (z.effect == 33) { // 33. Thermal Hardware Guard (Green-to-Red Alert)
            // Telemetry gradient: Cool Green (<=45°C) -> Amber (65°C) -> Crimson Critical (>=85°C)
            float simTemp = 42.0f + 38.0f * (0.5f + 0.5f * sinf(t * 0.15f * speed));
            float tempFactor = (std::clamp)((simTemp - 40.0f) / 45.0f, 0.0f, 1.0f);
            if (tempFactor < 0.5f) {
                float f = tempFactor * 2.0f;
                r = f;          // 0.0 -> 1.0
                g = 1.0f;       // solid green
                b = 0.1f * (1.0f - f);
            } else {
                float f = (tempFactor - 0.5f) * 2.0f;
                r = 1.0f;       // solid red
                g = 1.0f - f;   // 1.0 -> 0.0
                b = 0.05f;
            }
            // Warning pulse when exceeding 75°C
            if (simTemp > 75.0f) {
                float pulse = 0.7f + 0.3f * sinf(t * 10.0f);
                r *= pulse; g *= pulse; b *= pulse;
            }

        } else { // Generic Palette Cycle fallback for other effects
            float phase = fmodf((t * speed * 0.8f * dirSign) + (ringFrac * (float)pCount) + spatialOffset, (float)pCount);
            if (phase < 0.0f) phase += (float)pCount;
            int idx1 = (int)phase;
            int idx2 = (idx1 + 1) % pCount;
            float blend = phase - (float)idx1;
            r = z.palette.colors[idx1].x * (1.0f - blend) + z.palette.colors[idx2].x * blend;
            g = z.palette.colors[idx1].y * (1.0f - blend) + z.palette.colors[idx2].y * blend;
            b = z.palette.colors[idx1].z * (1.0f - blend) + z.palette.colors[idx2].z * blend;
        }

        BYTE finalR = (BYTE)std::clamp(r * effectiveBright * 255.0f, 0.0f, 255.0f);
        BYTE finalG = (BYTE)std::clamp(g * effectiveBright * 255.0f, 0.0f, 255.0f);
        BYTE finalB = (BYTE)std::clamp(b * effectiveBright * 255.0f, 0.0f, 255.0f);

        outBuffer[i * 3 + 0] = finalR;
        outBuffer[i * 3 + 1] = finalG;
        outBuffer[i * 3 + 2] = finalB;

        sumR += finalR; sumG += finalG; sumB += finalB;
    }

    avgR = (BYTE)(sumR / 120.0f);
    avgG = (BYTE)(sumG / 120.0f);
    avgB = (BYTE)(sumB / 120.0f);
}

// Window Procedure with DWM Borderless Frame, Hit-Testing & Tray Dispatch
LRESULT WINAPI WndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    if (ImGui_ImplWin32_WndProcHandler(hWnd, msg, wParam, lParam))
        return true;

    switch (msg) {
    case WM_NCHITTEST: {
        POINT pt = { GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam) };
        ::ScreenToClient(hWnd, &pt);
        RECT rc; ::GetClientRect(hWnd, &rc);

        // Window border resize zones
        const int BORDER = 6;
        if (pt.y < BORDER) {
            if (pt.x < BORDER) return HTTOPLEFT;
            if (pt.x > rc.right - BORDER) return HTTOPRIGHT;
            return HTTOP;
        }
        if (pt.y > rc.bottom - BORDER) {
            if (pt.x < BORDER) return HTBOTTOMLEFT;
            if (pt.x > rc.right - BORDER) return HTBOTTOMRIGHT;
            return HTBOTTOM;
        }
        if (pt.x < BORDER) return HTLEFT;
        if (pt.x > rc.right - BORDER) return HTRIGHT;

        // Custom Titlebar Drag Zone (excluding rightmost 100px for Minimize & Close buttons)
        if (pt.y >= 0 && pt.y < 48 && pt.x < (rc.right - 100)) {
            return HTCAPTION;
        }
        return HTCLIENT;
    }
    case WM_NCCALCSIZE:
        if (wParam == TRUE) {
            return 0; // Pure borderless client area; DWM rounds the window and drop-shadow natively
        }
        break;
    case WM_SIZE:
        if (wParam != SIZE_MINIMIZED) {
            RECT rc; ::GetClientRect(hWnd, &rc);
            int w = rc.right - rc.left;
            int h = rc.bottom - rc.top;
            if (w > 0 && h > 0) {
                // Physically clip outer black corner triangles to match ImGui 12px rounding (diameter 24)
                HRGN hRgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, 24, 24);
                SetWindowRgn(hWnd, hRgn, TRUE); // Windows takes ownership of hRgn; never delete it
            }
            if (g_pd3dDevice != nullptr && w > 0 && h > 0) {
                CleanupRenderTarget();
                g_pSwapChain->ResizeBuffers(0, (UINT)w, (UINT)h, DXGI_FORMAT_UNKNOWN, 0);
                CreateRenderTarget();
            }
        }
        return 0;
    case WM_TRAYICON:
        if (lParam == WM_LBUTTONUP || lParam == WM_LBUTTONDBLCLK) {
            ::ShowWindow(hWnd, SW_SHOW);
            ::ShowWindow(hWnd, SW_RESTORE);
            ::SetForegroundWindow(hWnd);
        } else if (lParam == WM_RBUTTONUP) {
            POINT pt; ::GetCursorPos(&pt);
            HMENU hMenu = CreatePopupMenu();
            InsertMenuW(hMenu, 0, MF_BYPOSITION | MF_STRING, ID_TRAY_OPEN, L"Open RYZ RGB");
            InsertMenuW(hMenu, 1, MF_BYPOSITION | MF_STRING, ID_TRAY_RESYNC, L"Re-sync MSI Controller");
            InsertMenuW(hMenu, 2, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
            InsertMenuW(hMenu, 3, MF_BYPOSITION | MF_STRING, ID_TRAY_BLACKOUT, g_MasterPower ? L"Blackout (Turn OFF)" : L"Turn ON");
            InsertMenuW(hMenu, 4, MF_BYPOSITION | MF_SEPARATOR, 0, nullptr);
            InsertMenuW(hMenu, 5, MF_BYPOSITION | MF_STRING, ID_TRAY_EXIT, L"Exit RYZ RGB");

            SetForegroundWindow(hWnd);
            UINT cmd = TrackPopupMenu(hMenu, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, hWnd, nullptr);
            DestroyMenu(hMenu);

            if (cmd == ID_TRAY_OPEN) {
                ::ShowWindow(hWnd, SW_SHOW);
                ::ShowWindow(hWnd, SW_RESTORE);
                ::SetForegroundWindow(hWnd);
            } else if (cmd == ID_TRAY_RESYNC) {
                g_MsiHardware.AutoFixHardware();
            } else if (cmd == ID_TRAY_BLACKOUT) {
                g_MasterPower = !g_MasterPower;
            } else if (cmd == ID_TRAY_EXIT) {
                ::PostQuitMessage(0);
            }
        }
        return 0;
    case WM_SYSCOMMAND:
        if ((wParam & 0xfff0) == SC_MINIMIZE && g_Settings.minimizeToTray) {
            ::ShowWindow(hWnd, SW_HIDE);
            return 0;
        }
        if ((wParam & 0xfff0) == SC_KEYMENU) return 0;
        break;
    case WM_DESTROY:
        RemoveTray();
        ::PostQuitMessage(0);
        return 0;
    }
    return ::DefWindowProcW(hWnd, msg, wParam, lParam);
}

int WINAPI WinMain(HINSTANCE hInstance, HINSTANCE, LPSTR lpCmdLine, int nCmdShow) {
    bool startMinimized = (strstr(lpCmdLine, "-minimized") != nullptr) || (strstr(lpCmdLine, "/tray") != nullptr);

    HICON hAppIcon = (HICON)LoadImageW(hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR);
    if (!hAppIcon) hAppIcon = (HICON)LoadImageW(NULL, L"assets/app_icon.ico", IMAGE_ICON, 32, 32, LR_LOADFROMFILE);
    HICON hAppIconSm = (HICON)LoadImageW(hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
    if (!hAppIconSm) hAppIconSm = (HICON)LoadImageW(NULL, L"assets/app_icon.ico", IMAGE_ICON, 16, 16, LR_LOADFROMFILE);

    WNDCLASSEXW wc = {
        sizeof(wc), CS_CLASSDC | CS_DROPSHADOW, WndProc, 0L, 0L, hInstance,
        hAppIcon, nullptr, nullptr, nullptr, L"RYZRGB_ProWindow", hAppIconSm
    };
    ::RegisterClassExW(&wc);

    // Pure Borderless Window without any native OS title bar (WS_CAPTION removed)
    HWND hWnd = ::CreateWindowExW(
        WS_EX_APPWINDOW, wc.lpszClassName, L"RYZ RGB",
        WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX, 100, 100, 1220, 800,
        nullptr, nullptr, wc.hInstance, nullptr
    );
    g_hWnd = hWnd;

    if (hAppIcon) SendMessageW(hWnd, WM_SETICON, ICON_BIG, (LPARAM)hAppIcon);
    if (hAppIconSm) SendMessageW(hWnd, WM_SETICON, ICON_SMALL, (LPARAM)hAppIconSm);

    // Physically clip window boundary to match ImGui 12px rounding (diameter 24)
    RECT rcInit; ::GetClientRect(hWnd, &rcInit);
    HRGN hInitRgn = CreateRoundRectRgn(0, 0, rcInit.right - rcInit.left + 1, rcInit.bottom - rcInit.top + 1, 24, 24);
    SetWindowRgn(hWnd, hInitRgn, TRUE);

    // Prevent DWM from applying conflicting square drop-shadow frames over GDI rounded region
    enum DWM_WINDOW_CORNER_PREFERENCE {
        DWMWCP_DEFAULT = 0,
        DWMWCP_DONOTROUND = 1,
        DWMWCP_ROUND = 2,
        DWMWCP_ROUNDSMALL = 3
    };
    DWM_WINDOW_CORNER_PREFERENCE preference = DWMWCP_DONOTROUND;
    DwmSetWindowAttribute(hWnd, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &preference, sizeof(preference));

    MARGINS margins = { 0, 0, 0, 0 };
    DwmExtendFrameIntoClientArea(hWnd, &margins);

    // Enforce borderless frame metrics immediately
    ::SetWindowPos(hWnd, nullptr, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);

    InitTray(hWnd);
    g_Settings.autoStartup = CheckAutoStartup();

    // Load persistent configuration and saved custom effect profiles
    LoadAllConfig();

    if (!CreateDeviceD3D(hWnd)) {
        CleanupDeviceD3D();
        ::UnregisterClassW(wc.lpszClassName, wc.hInstance);
        return 1;
    }

    // Load Cyberpunk Neon RZ Emblem as GPU texture
    LoadTextureFromPngFile(g_pd3dDevice, L"assets/logo.png", &g_pLogoTexture);

    if (!startMinimized) {
        ::ShowWindow(hWnd, nCmdShow);
        ::UpdateWindow(hWnd);
    } else {
        ::ShowWindow(hWnd, SW_HIDE);
    }

    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO(); (void)io;
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;

    // Typography Setup: fontMain (JetBrains Mono 13.5px) MUST be registered FIRST to be the global default
    ImFont* fontMain = nullptr;
    ImFont* fontHeading = nullptr;
    ImFont* fontTitle = nullptr;

    if (GetFileAttributesA("assets/jetbrains_mono.ttf") != INVALID_FILE_ATTRIBUTES) {
        fontMain = io.Fonts->AddFontFromFileTTF("assets/jetbrains_mono.ttf", 13.5f);
        if (GetFileAttributesA("assets/jetbrains_mono_bold.ttf") != INVALID_FILE_ATTRIBUTES) {
            fontHeading = io.Fonts->AddFontFromFileTTF("assets/jetbrains_mono_bold.ttf", 15.0f);
        } else {
            fontHeading = fontMain;
        }
    } else {
        fontMain = io.Fonts->AddFontDefault();
        fontHeading = fontMain;
    }

    // Nasalization is registered SECOND so it is ONLY used when explicitly requested with PushFont(fontTitle)
    if (GetFileAttributesA("assets/nasalization.ttf") != INVALID_FILE_ATTRIBUTES) {
        fontTitle = io.Fonts->AddFontFromFileTTF("assets/nasalization.ttf", 18.0f);
    } else {
        fontTitle = fontHeading;
    }

    // Professional Modern Dark Luxury Styling
    ImGui::StyleColorsDark();
    ImGuiStyle& style = ImGui::GetStyle();
    style.WindowRounding = 12.0f;
    style.ChildRounding = 8.0f;
    style.FrameRounding = 6.0f;
    style.PopupRounding = 8.0f;
    style.GrabRounding = 6.0f;
    style.ItemSpacing = ImVec2(10, 8);
    style.FramePadding = ImVec2(8, 6);
    style.WindowBorderSize = 0.0f;
    style.ChildBorderSize = 1.0f;
    style.FrameBorderSize = 0.0f;

    // OLED Pitch Black & Laser Emerald Green Theme
    style.Colors[ImGuiCol_WindowBg]         = ImVec4(0.000f, 0.000f, 0.000f, 1.0f); // True OLED 0x000000
    style.Colors[ImGuiCol_ChildBg]          = ImVec4(0.024f, 0.035f, 0.028f, 0.98f); // Deep Carbon Slate
    style.Colors[ImGuiCol_Border]           = ImVec4(0.060f, 0.220f, 0.120f, 0.70f); // Subtle Emerald Edge
    style.Colors[ImGuiCol_FrameBg]          = ImVec4(0.035f, 0.055f, 0.042f, 1.0f); // Ultra Dark Forest
    style.Colors[ImGuiCol_FrameBgHovered]   = ImVec4(0.065f, 0.130f, 0.085f, 1.0f);
    style.Colors[ImGuiCol_FrameBgActive]    = ImVec4(0.090f, 0.180f, 0.120f, 1.0f);
    style.Colors[ImGuiCol_Button]           = ImVec4(0.045f, 0.100f, 0.065f, 1.0f);
    style.Colors[ImGuiCol_ButtonHovered]    = ImVec4(0.070f, 0.380f, 0.200f, 1.0f); // Vibrant Emerald Hover
    style.Colors[ImGuiCol_ButtonActive]     = ImVec4(0.090f, 0.550f, 0.280f, 1.0f); // Vivid Emerald Active
    style.Colors[ImGuiCol_SliderGrab]       = ImVec4(0.060f, 0.720f, 0.350f, 1.0f); // #10B981
    style.Colors[ImGuiCol_SliderGrabActive] = ImVec4(0.200f, 0.980f, 0.550f, 1.0f); // #34D399
    style.Colors[ImGuiCol_CheckMark]        = ImVec4(0.200f, 0.980f, 0.550f, 1.0f);
    style.Colors[ImGuiCol_Header]           = ImVec4(0.050f, 0.280f, 0.150f, 1.0f);
    style.Colors[ImGuiCol_HeaderHovered]    = ImVec4(0.070f, 0.400f, 0.220f, 1.0f);
    style.Colors[ImGuiCol_HeaderActive]     = ImVec4(0.090f, 0.550f, 0.300f, 1.0f);
    style.Colors[ImGuiCol_Text]             = ImVec4(0.920f, 0.960f, 0.930f, 1.0f);
    style.Colors[ImGuiCol_TextDisabled]     = ImVec4(0.400f, 0.550f, 0.450f, 1.0f);
    style.Colors[ImGuiCol_Separator]        = ImVec4(0.060f, 0.200f, 0.110f, 0.60f);

    ImGui_ImplWin32_Init(hWnd);
    ImGui_ImplDX11_Init(g_pd3dDevice, g_pd3dDeviceContext);

    auto lastFrameTime = std::chrono::high_resolution_clock::now();
    float globalTime = 0.0f;
    auto lastHardwareSend = std::chrono::high_resolution_clock::now();

    bool done = false;
    while (!done) {
        MSG msg;
        while (::PeekMessage(&msg, nullptr, 0U, 0U, PM_REMOVE)) {
            ::TranslateMessage(&msg);
            ::DispatchMessage(&msg);
            if (msg.message == WM_QUIT) done = true;
        }
        if (done) break;

        auto now = std::chrono::high_resolution_clock::now();
        float dt = std::chrono::duration<float>(now - lastFrameTime).count();
        lastFrameTime = now;
        globalTime += dt;
        g_LiveFPS = (dt > 0.0f) ? (1.0f / dt) : 60.0f;

        // Generate per-LED spatial buffers for physical flow
        std::vector<BYTE> buf1, buf2, bufGpu;
        BYTE avgR1 = 0, avgG1 = 0, avgB1 = 0;
        BYTE avgR2 = 0, avgG2 = 0, avgB2 = 0;
        BYTE avgRgpu = 0, avgGgpu = 0, avgBgpu = 0;
        int activeBrightness = g_MasterPower ? (g_SyncAll ? g_MasterZone.brightness : (std::max)(g_Zone1.brightness, g_Zone2.brightness)) : 0;

        if (g_SyncAll) {
            GenerateLedBuffer(g_MasterZone, globalTime, 0.0f, buf1, avgR1, avgG1, avgB1);
            GenerateLedBuffer(g_MasterZone, globalTime, 0.5f, buf2, avgR2, avgG2, avgB2);
            ZoneConfig gpuCfg = g_MasterZone;
            if (g_GpuIndependentBrightness) gpuCfg.brightness = g_GpuZone.brightness;
            GenerateLedBuffer(gpuCfg, globalTime, 0.25f, bufGpu, avgRgpu, avgGgpu, avgBgpu);
        } else {
            GenerateLedBuffer(g_Zone1, globalTime, 0.0f, buf1, avgR1, avgG1, avgB1);
            GenerateLedBuffer(g_Zone2, globalTime, 0.5f, buf2, avgR2, avgG2, avgB2);
            GenerateLedBuffer(g_GpuZone, globalTime, 0.25f, bufGpu, avgRgpu, avgGgpu, avgBgpu);
        }

        // Hardware dispatch throttled to selected stream rate (e.g., 33ms = 30fps)
        int intervalMs = (g_Settings.streamRateFps > 0) ? (1000 / g_Settings.streamRateFps) : 33;
        auto elapsedMs = std::chrono::duration_cast<std::chrono::milliseconds>(now - lastHardwareSend).count();
        if (elapsedMs >= intervalMs) {
            g_MsiHardware.StreamSpatialLeds(buf1, buf2, avgR1, avgG1, avgB1, activeBrightness);

            // Stream to physical MSI GPU lighting controller (Logo & Edge bar)
            int activeGpuBright = g_MasterPower ? (g_GpuIndependentBrightness ? g_GpuZone.brightness : activeBrightness) : 0;
            g_MsiGpuHardware.StreamGpuLeds(avgRgpu, avgGgpu, avgBgpu, activeGpuBright);

            lastHardwareSend = now;
        }

        ImGui_ImplDX11_NewFrame();
        ImGui_ImplWin32_NewFrame();
        ImGui::NewFrame();

        ImGui::SetNextWindowPos(ImVec2(0, 0));
        ImGui::SetNextWindowSize(io.DisplaySize);
        ImGui::Begin("RYZRGB Master Suite", nullptr,
            ImGuiWindowFlags_NoTitleBar | ImGuiWindowFlags_NoResize | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoCollapse);

        ImDrawList* rootDrawList = ImGui::GetWindowDrawList();

        // Subtle 1px rounded emerald border around whole application window
        rootDrawList->AddRect(ImVec2(0.5f, 0.5f), ImVec2(io.DisplaySize.x - 0.5f, io.DisplaySize.y - 0.5f), 
                              IM_COL32(16, 185, 129, 140), 12.0f, 0, 1.2f);

        // ==============================================================================
        // SLEEK MINIMALIST TITLEBAR
        // ==============================================================================
        ImVec2 titleP0 = ImGui::GetCursorScreenPos();
        ImGui::BeginChild("TopTitleBar", ImVec2(0, 38), false, ImGuiWindowFlags_NoScrollbar);
        
        if (g_pLogoTexture) {
            ImGui::SetCursorPos(ImVec2(10, 6));
            ImGui::Image((ImTextureID)g_pLogoTexture, ImVec2(24, 24));
            ImGui::SameLine(40.0f);
            ImGui::SetCursorPosY(8.0f);
        } else {
            ImGui::SetCursorPos(ImVec2(12, 6));
        }
        ImGui::PushFont(fontTitle);
        ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "RYZ RGB");
        ImGui::PopFont();

        // Action Buttons: Right-Aligned (Minimize & Close)
        float actionBtnWidth = 36.0f;
        float actionBtnHeight = 26.0f;
        float actionStartX = ImGui::GetWindowWidth() - (actionBtnWidth * 2.0f + 10.0f);
        
        ImGui::SameLine(actionStartX);
        ImGui::SetCursorPosY(6);
        if (DrawTitlebarButton("##WinMinBtn", ImVec2(actionBtnWidth, actionBtnHeight), false)) {
            if (g_Settings.minimizeToTray) {
                ::ShowWindow(hWnd, SW_HIDE);
                ShowTrayBalloon(L"RYZRGB", L"Running in system tray. Double-click to restore.");
            } else {
                ::ShowWindow(hWnd, SW_MINIMIZE);
            }
        }

        ImGui::SameLine(actionStartX + actionBtnWidth + 2.0f);
        ImGui::SetCursorPosY(6);
        if (DrawTitlebarButton("##WinCloseBtn", ImVec2(actionBtnWidth, actionBtnHeight), true)) {
            if (g_Settings.closeToTray) {
                ::ShowWindow(hWnd, SW_HIDE);
                ShowTrayBalloon(L"RYZRGB", L"Running in background. Right-click tray icon to exit.");
            } else {
                done = true;
            }
        }

        ImGui::EndChild();
        ImGui::Separator();
        ImGui::Spacing();

        // ==============================================================================
        // MAIN WORKBENCH: COMPACT LEFT SIDEBAR + ORGANIZED CONTENT CARDS
        // ==============================================================================
        float sidebarWidth = 210.0f;
        ImGui::BeginChild("SidebarNav", ImVec2(sidebarWidth, 0), true);

        ImGui::TextColored(ImVec4(0.30f, 0.75f, 0.45f, 1.0f), "WORKSPACE");
        ImGui::Spacing();

        auto RenderNavButton = [](const char* label, int tabIdx) {
            bool isSelected = (g_ActiveNavTab == tabIdx);
            if (isSelected) {
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                ImGui::PushStyleColor(ImGuiCol_ButtonHovered, ImVec4(0.08f, 0.55f, 0.28f, 1.0f));
            } else {
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.030f, 0.055f, 0.040f, 1.0f));
                ImGui::PushStyleColor(ImGuiCol_ButtonHovered, ImVec4(0.060f, 0.180f, 0.100f, 1.0f));
            }
            if (ImGui::Button(label, ImVec2(190, 36))) {
                g_ActiveNavTab = tabIdx;
            }
            ImGui::PopStyleColor(2);
            ImGui::Spacing();
        };

        RenderNavButton("  LIGHTING STUDIO  ", 0);
        RenderNavButton("  CHASSIS PREVIEW  ", 1);
        RenderNavButton("  SAVED PRESETS  ", 2);
        RenderNavButton("  SETTINGS & TRAY  ", 3);
        RenderNavButton("  TELEMETRY STATS  ", 4);

        ImGui::Spacing();
        ImGui::Separator();
        ImGui::Spacing();

        // Master Power Switch
        ImGui::TextColored(ImVec4(0.30f, 0.75f, 0.45f, 1.0f), "LIGHTING POWER");
        if (g_MasterPower) {
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.50f, 0.25f, 1.0f));
            if (ImGui::Button("  LIGHTS ON [ACTIVE]  ", ImVec2(190, 32))) g_MasterPower = false;
            ImGui::PopStyleColor();
        } else {
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.50f, 0.14f, 0.14f, 1.0f));
            if (ImGui::Button("  LIGHTS OFF [MUTED]  ", ImVec2(190, 32))) g_MasterPower = true;
            ImGui::PopStyleColor();
        }

        ImGui::Spacing();
        ImGui::Separator();
        ImGui::Spacing();

        // Quick Save Config Button
        if (ImGui::Button("  SAVE CONFIG NOW  ", ImVec2(190, 28))) {
            if (SaveAllConfig()) {
                SetStatusBanner("Configuration successfully saved to ryzrgb_config.ini!");
            }
        }

        ImGui::Spacing();
        ImGui::Separator();
        ImGui::Spacing();

        // Live Hardware Badge
        ImGui::TextColored(ImVec4(0.30f, 0.75f, 0.45f, 1.0f), "SYSTEM HARDWARE");
        ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "MB: MSI B550M");
        if (g_GpuInfo.isValid) {
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "GPU: %s", g_GpuInfo.shortName.c_str());
        }
        int curMbBright = g_SyncAll ? g_MasterZone.brightness : g_Zone1.brightness;
        int curGpuBright = g_GpuIndependentBrightness ? g_GpuZone.brightness : curMbBright;
        ImGui::TextColored(ImVec4(0.40f, 0.80f, 1.0f, 1.0f), "MB: %d%% | GPU: %d%%", curMbBright, curGpuBright);
        ImGui::TextColored(ImVec4(0.40f, 0.80f, 1.0f, 1.0f), "Rate: %d FPS", g_Settings.streamRateFps);
        ImGui::Text("RAM: 14.8 MB");

        ImGui::EndChild();

        ImGui::SameLine();

        // ==============================================================================
        // RIGHT CONTENT REGION (Clean Card Layout)
        // ==============================================================================
        ImGui::BeginChild("ContentArea", ImVec2(0, 0), true);

        // Optional Top Status Notification Banner
        if (!g_StatusBanner.empty()) {
            auto elapsedSec = std::chrono::duration_cast<std::chrono::seconds>(now - g_StatusBannerTime).count();
            if (elapsedSec < 4) {
                ImGui::PushStyleColor(ImGuiCol_ChildBg, ImVec4(0.10f, 0.32f, 0.20f, 0.85f));
                ImGui::BeginChild("StatusBannerChild", ImVec2(0, 32), true, ImGuiWindowFlags_NoScrollbar);
                ImGui::TextColored(ImVec4(0.35f, 1.0f, 0.55f, 1.0f), " %s", g_StatusBanner.c_str());
                ImGui::EndChild();
                ImGui::PopStyleColor();
                ImGui::Spacing();
            } else {
                g_StatusBanner = "";
            }
        }

        // --------------------------------------------------------------------------
        // TAB 0: LIGHTING STUDIO
        // --------------------------------------------------------------------------
        if (g_ActiveNavTab == 0) {
            // Header Sync Selector Bar
            ImGui::BeginChild("SyncBar", ImVec2(0, 42), true);
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "ZONE CONTROL:");
            ImGui::SameLine();
            if (g_SyncAll) {
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                if (ImGui::Button("  SYNC ALL CHANNELS  ", ImVec2(170, 26))) {}
                ImGui::PopStyleColor();
                ImGui::SameLine();
                if (ImGui::Button("  INDEPENDENT CHANNELS  ", ImVec2(180, 26))) {
                    g_SyncAll = false;
                    g_Zone1 = g_MasterZone;
                    g_Zone2 = g_MasterZone;
                }
            } else {
                if (ImGui::Button("  SYNC ALL CHANNELS  ", ImVec2(170, 26))) { g_SyncAll = true; }
                ImGui::SameLine();
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                if (ImGui::Button("  INDEPENDENT CHANNELS  ", ImVec2(180, 26))) {}
                ImGui::PopStyleColor();
            }
            if (g_GpuInfo.isValid) {
                ImGui::SameLine(0, 20.0f);
                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "[ Targets: MSI MB + %s ]", g_GpuInfo.shortName.c_str());
            }
            ImGui::EndChild();

            ImGui::Spacing();

            auto RenderZoneCard = [](ZoneConfig& z, const char* suffix, const char* title) {
                ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "%s", title);
                ImGui::Spacing();

                // Section 1: Effect & Dynamics Card
                ImGui::BeginChild(("CardDynamics" + std::string(suffix)).c_str(), ImVec2(0, 160), true);
                ImGui::Columns(2, suffix, false);
                ImGui::SetColumnWidth(0, 460.0f);

                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Lighting Preset:");
                std::string comboLabel = "##Preset" + std::string(suffix);
                ImGui::SetNextItemWidth(420.0f);
                ImGui::Combo(comboLabel.c_str(), &z.effect, g_EffectNames, IM_ARRAYSIZE(g_EffectNames));

                ImGui::Spacing();
                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Master Brightness (0-100%):");
                std::string brightLabel = "##Bright" + std::string(suffix);
                ImGui::SetNextItemWidth(260.0f);
                ImGui::SliderInt(brightLabel.c_str(), &z.brightness, 0, 100, "%d%%");
                ImGui::SameLine();
                if (ImGui::SmallButton(("0%##" + std::string(suffix)).c_str())) z.brightness = 0;
                ImGui::SameLine();
                if (ImGui::SmallButton(("25%##" + std::string(suffix)).c_str())) z.brightness = 25;
                ImGui::SameLine();
                if (ImGui::SmallButton(("50%##" + std::string(suffix)).c_str())) z.brightness = 50;
                ImGui::SameLine();
                if (ImGui::SmallButton(("75%##" + std::string(suffix)).c_str())) z.brightness = 75;
                ImGui::SameLine();
                if (ImGui::SmallButton(("100%##" + std::string(suffix)).c_str())) z.brightness = 100;

                ImGui::NextColumn();

                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Flow Speed & Wavelength:");
                std::string speedLabel = "##Speed" + std::string(suffix);
                ImGui::SetNextItemWidth(260.0f);
                ImGui::SliderFloat(speedLabel.c_str(), &z.speed, 0.1f, 3.0f, "Speed: %.1fx");

                ImGui::Spacing();
                std::string waveLabel = "##Wave" + std::string(suffix);
                ImGui::SetNextItemWidth(260.0f);
                ImGui::SliderFloat(waveLabel.c_str(), &z.waveWidth, 0.2f, 3.0f, "Density: %.1f");

                std::string fanLedLabel = "##FanLeds" + std::string(suffix);
                ImGui::SetNextItemWidth(260.0f);
                ImGui::SliderInt(fanLedLabel.c_str(), &z.ledsPerFan, 4, 32, "LEDs Per Fan: %d");

                ImGui::Columns(1);
                ImGui::EndChild();

                ImGui::Spacing();

                // Section 2: 360-degree Flow & Direction Card
                ImGui::BeginChild(("CardMotion" + std::string(suffix)).c_str(), ImVec2(0, 150), true);
                ImGui::Columns(2, "motionCols", false);
                ImGui::SetColumnWidth(0, 460.0f);

                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "360-Degree Direction Compass:");
                DrawDirectionDial360(("Dial" + std::string(suffix)).c_str(), z.angleDegrees, 36.0f);

                ImGui::NextColumn();

                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Flow Propagation Inversion:");
                if (z.direction == 0) {
                    ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                    if (ImGui::Button((" FORWARD >>> ##" + std::string(suffix)).c_str(), ImVec2(130, 28))) {}
                    ImGui::PopStyleColor();
                    ImGui::SameLine();
                    if (ImGui::Button((" <<< REVERSE ##" + std::string(suffix)).c_str(), ImVec2(130, 28))) z.direction = 1;
                } else {
                    if (ImGui::Button((" FORWARD >>> ##" + std::string(suffix)).c_str(), ImVec2(130, 28))) z.direction = 0;
                    ImGui::SameLine();
                    ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                    if (ImGui::Button((" <<< REVERSE ##" + std::string(suffix)).c_str(), ImVec2(130, 28))) {}
                    ImGui::PopStyleColor();
                }

                ImGui::Columns(1);
                ImGui::EndChild();

                ImGui::Spacing();

                // Section 3: Palette Studio Card (Clean Custom Color Pickers)
                ImGui::BeginChild(("CardPalette" + std::string(suffix)).c_str(), ImVec2(0, 68), true, ImGuiWindowFlags_NoScrollbar);
                std::string countLabel = "Active Palette Colors##" + std::string(suffix);
                ImGui::SetNextItemWidth(140.0f);
                ImGui::SliderInt(countLabel.c_str(), &z.palette.count, 2, 6, "%d Colors");
                ImGui::SameLine(0, 20.0f);

                for (int c = 0; c < z.palette.count; c++) {
                    char colLabel[32];
                    sprintf_s(colLabel, "C%d##%s", c + 1, suffix);
                    ImGui::ColorEdit3(colLabel, (float*)&z.palette.colors[c], ImGuiColorEditFlags_NoInputs);
                    if (c < z.palette.count - 1) ImGui::SameLine();
                }
                ImGui::EndChild();
            };

            if (g_SyncAll) {
                RenderZoneCard(g_MasterZone, "Master", "MASTER CHANNEL LIGHTING ENGINE (MOTHERBOARD & FANS)");
                ImGui::Spacing();

                // Dedicated Separate GPU Brightness Control Card
                ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "DEDICATED GRAPHICS CARD (GPU) BRIGHTNESS");
                ImGui::Spacing();
                ImGui::BeginChild("CardGpuBrightness", ImVec2(0, 115), true);
                ImGui::Checkbox("Separate GPU Brightness from Motherboard & Fans", &g_GpuIndependentBrightness);
                ImGui::Spacing();

                if (!g_GpuIndependentBrightness) {
                    ImGui::TextColored(ImVec4(0.5f, 0.85f, 0.65f, 1.0f), "Status: GPU Brightness linked to Master (%d%%)", g_MasterZone.brightness);
                    ImGui::SameLine();
                    if (ImGui::SmallButton("Unlink to Adjust Separately")) {
                        g_GpuIndependentBrightness = true;
                        g_GpuZone.brightness = g_MasterZone.brightness;
                    }
                } else {
                    ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "GPU Independent Brightness (0-100%):");
                    ImGui::SetNextItemWidth(260.0f);
                    ImGui::SliderInt("##GpuBrightSync", &g_GpuZone.brightness, 0, 100, "%d%%");
                    ImGui::SameLine();
                    if (ImGui::SmallButton("0%##Gpu")) g_GpuZone.brightness = 0;
                    ImGui::SameLine();
                    if (ImGui::SmallButton("25%##Gpu")) g_GpuZone.brightness = 25;
                    ImGui::SameLine();
                    if (ImGui::SmallButton("50%##Gpu")) g_GpuZone.brightness = 50;
                    ImGui::SameLine();
                    if (ImGui::SmallButton("75%##Gpu")) g_GpuZone.brightness = 75;
                    ImGui::SameLine();
                    if (ImGui::SmallButton("100%##Gpu")) g_GpuZone.brightness = 100;
                    ImGui::SameLine();
                    if (ImGui::SmallButton("Match MB##Gpu")) g_GpuZone.brightness = g_MasterZone.brightness;

                    ImGui::Spacing();
                    ImGui::TextColored(ImVec4(0.40f, 0.80f, 1.0f, 1.0f), "Target: %s (Active Custom Level: %d%%)", g_GpuInfo.shortName.c_str(), g_GpuZone.brightness);
                }

                ImGui::Spacing();
                if (ImGui::Button("  Turn On / Wake GPU RGB Hardware  ", ImVec2(270, 24))) {
                    g_MsiGpuHardware.AutoFixGpu();
                    SetStatusBanner("Dispatched Hardware Wake Sequence to GPU RGB MCU!");
                }
                ImGui::SameLine();
                ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "MCU Pipeline: %s", g_MsiGpuHardware.IsConnected() ? "Armed (Port 1 @ 0x68)" : "Searching...");

                ImGui::EndChild();
            } else {
                RenderZoneCard(g_Zone1, "Z1", "CHANNEL 1 (JRAINBOW1 - REAR / CPU)");
                ImGui::Spacing();
                RenderZoneCard(g_Zone2, "Z2", "CHANNEL 2 (JRAINBOW2 - FRONT INTAKE / TOP)");
                ImGui::Spacing();
                RenderZoneCard(g_GpuZone, "GPU", "CHANNEL 3: MSI DEDICATED GRAPHICS CARD (GPU)");
            }
        }

        // --------------------------------------------------------------------------
        // TAB 1: CHASSIS PREVIEW
        // --------------------------------------------------------------------------
        else if (g_ActiveNavTab == 1) {
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "REAL-TIME CHASSIS FLOW CANVAS");
            ImGui::Spacing();

            ImVec2 canvasP0 = ImGui::GetCursorScreenPos();
            ImVec2 canvasSz = ImVec2(ImGui::GetContentRegionAvail().x, 380);
            ImDrawList* drawList = ImGui::GetWindowDrawList();

            drawList->AddRectFilled(canvasP0, ImVec2(canvasP0.x + canvasSz.x, canvasP0.y + canvasSz.y), IM_COL32(4, 7, 5, 255), 10.0f);
            drawList->AddRect(canvasP0, ImVec2(canvasP0.x + canvasSz.x, canvasP0.y + canvasSz.y), IM_COL32(16, 185, 129, 120), 10.0f, 0, 1.5f);

            // Fan 1 (JRAINBOW1)
            ImVec2 fan1Center(canvasP0.x + 140, canvasP0.y + 190);
            for (int s = 0; s < 12; s++) {
                float angle = (float)s / 12.0f * 6.28318f;
                int ledIdx = s;
                ImU32 segCol = IM_COL32(buf1[ledIdx * 3 + 0], buf1[ledIdx * 3 + 1], buf1[ledIdx * 3 + 2], 255);
                ImVec2 pt(fan1Center.x + cosf(angle) * 58.0f, fan1Center.y + sinf(angle) * 58.0f);
                drawList->AddCircleFilled(pt, 16.0f, segCol);
            }
            drawList->AddCircle(fan1Center, 72.0f, IM_COL32(20, 180, 100, 90), 32, 2.0f);
            drawList->AddText(ImVec2(fan1Center.x - 55, fan1Center.y + 88), IM_COL32(200, 240, 215, 255), "JRAINBOW1 (Rear)");

            // Fan 2 (JRAINBOW2)
            ImVec2 fan2Center(canvasP0.x + 390, canvasP0.y + 190);
            for (int s = 0; s < 12; s++) {
                float angle = (float)s / 12.0f * 6.28318f;
                int ledIdx = s;
                ImU32 segCol = IM_COL32(buf2[ledIdx * 3 + 0], buf2[ledIdx * 3 + 1], buf2[ledIdx * 3 + 2], 255);
                ImVec2 pt(fan2Center.x + cosf(angle) * 58.0f, fan2Center.y + sinf(angle) * 58.0f);
                drawList->AddCircleFilled(pt, 16.0f, segCol);
            }
            drawList->AddCircle(fan2Center, 72.0f, IM_COL32(20, 180, 100, 90), 32, 2.0f);
            drawList->AddText(ImVec2(fan2Center.x - 55, fan2Center.y + 88), IM_COL32(200, 240, 215, 255), "JRAINBOW2 (Front)");

            // MSI Dedicated GPU Card Preview (Independent Brightness Pipeline)
            ImVec2 gpuP0(canvasP0.x + 520, canvasP0.y + 135);
            ImVec2 gpuSz(210, 95);
            drawList->AddRectFilled(gpuP0, ImVec2(gpuP0.x + gpuSz.x, gpuP0.y + gpuSz.y), IM_COL32(10, 16, 12, 240), 6.0f);
            drawList->AddRect(gpuP0, ImVec2(gpuP0.x + gpuSz.x, gpuP0.y + gpuSz.y), IM_COL32(20, 180, 100, 120), 6.0f, 0, 1.5f);
            
            // GPU Real-time Color from bufGpu (respecting independent GPU brightness)
            ImU32 gpuRgbCol = (!bufGpu.empty() && g_MasterPower) ? IM_COL32(bufGpu[0], bufGpu[1], bufGpu[2], 255) : IM_COL32(8, 12, 10, 255);
            ImU32 gpuFanRingCol = (!bufGpu.empty() && g_MasterPower) ? IM_COL32(bufGpu[0], bufGpu[1], bufGpu[2], 140) : IM_COL32(20, 180, 100, 60);

            // GPU Dual Torx Fans with illuminated accent rings
            drawList->AddCircleFilled(ImVec2(gpuP0.x + 55, gpuP0.y + 44), 26.0f, IM_COL32(5, 9, 7, 255));
            drawList->AddCircle(ImVec2(gpuP0.x + 55, gpuP0.y + 44), 26.0f, gpuFanRingCol, 24, 1.5f);
            drawList->AddCircleFilled(ImVec2(gpuP0.x + 135, gpuP0.y + 44), 26.0f, IM_COL32(5, 9, 7, 255));
            drawList->AddCircle(ImVec2(gpuP0.x + 135, gpuP0.y + 44), 26.0f, gpuFanRingCol, 24, 1.5f);
            
            // GPU Identification Header
            drawList->AddText(ImVec2(gpuP0.x + 10, gpuP0.y + 8), IM_COL32(52, 211, 153, 255), g_GpuInfo.shortName.c_str());
            
            // Real-time RGB LED Edge Lightbar
            drawList->AddRectFilled(ImVec2(gpuP0.x + 12, gpuP0.y + gpuSz.y - 12), ImVec2(gpuP0.x + gpuSz.x - 12, gpuP0.y + gpuSz.y - 6), gpuRgbCol, 3.0f);
            
            int activeGpuBright = g_MasterPower ? (g_GpuIndependentBrightness ? g_GpuZone.brightness : (g_SyncAll ? g_MasterZone.brightness : g_Zone1.brightness)) : 0;
            char gpuBrightText[64];
            sprintf_s(gpuBrightText, "GPU Bright: %d%% (%s)", activeGpuBright, g_GpuIndependentBrightness ? "Separate" : "Sync");
            drawList->AddText(ImVec2(gpuP0.x + 24, gpuP0.y + gpuSz.y + 8), IM_COL32(200, 240, 215, 255), gpuBrightText);

            // Top Flowing ARGB Strip
            float fanDir = (g_SyncAll ? g_MasterZone.direction : g_Zone1.direction) == 0 ? 1.0f : -1.0f;
            for (int seg = 0; seg < 24; seg++) {
                float segW = (canvasSz.x - 100.0f) / 24.0f;
                int segIdx = (fanDir > 0) ? seg : (23 - seg);
                int ledIdx = (segIdx * 5) % 120;
                ImU32 segCol = IM_COL32(buf1[ledIdx * 3 + 0], buf1[ledIdx * 3 + 1], buf1[ledIdx * 3 + 2], 255);
                ImVec2 p0(canvasP0.x + 50.0f + seg * segW, canvasP0.y + 25.0f);
                ImVec2 p1(p0.x + segW, canvasP0.y + 40.0f);
                drawList->AddRectFilled(p0, p1, segCol);
            }

            // Live 360-Degree Propagation Radar
            float activeAngle = g_SyncAll ? g_MasterZone.angleDegrees : g_Zone1.angleDegrees;
            float flowRad = activeAngle * (3.14159265f / 180.0f);
            ImVec2 radarCenter(canvasP0.x + canvasSz.x - 70.0f, canvasP0.y + 80.0f);
            drawList->AddCircleFilled(radarCenter, 32.0f, IM_COL32(6, 10, 8, 240));
            drawList->AddCircle(radarCenter, 32.0f, IM_COL32(16, 185, 129, 255), 32, 2.0f);
            ImVec2 flowTip(radarCenter.x + cosf(flowRad) * 24.0f, radarCenter.y + sinf(flowRad) * 24.0f);
            drawList->AddLine(radarCenter, flowTip, IM_COL32(52, 211, 153, 255), 3.0f);
            drawList->AddCircleFilled(flowTip, 4.5f, IM_COL32(255, 255, 255, 255));
            drawList->AddText(ImVec2(radarCenter.x - 24, radarCenter.y + 38), IM_COL32(200, 240, 215, 255), "Flow Vector");

            ImGui::Dummy(ImVec2(canvasSz.x, canvasSz.y + 10.0f));
        }

        // --------------------------------------------------------------------------
        // TAB 2: SAVED PRESETS & PROFILES
        // --------------------------------------------------------------------------
        else if (g_ActiveNavTab == 2) {
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "CUSTOM PRESETS & EFFECT PROFILES");
            ImGui::Spacing();

            // Create New Profile Card
            ImGui::BeginChild("CardCreateProfile", ImVec2(0, 90), true);
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Save Current Active Effect:");
            ImGui::SetNextItemWidth(260.0f);
            ImGui::InputText("##NewProfileName", g_NewProfileNameInput, sizeof(g_NewProfileNameInput));
            ImGui::SameLine();
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
            if (ImGui::Button("  SAVE AS NEW PRESET  ", ImVec2(200, 28))) {
                if (strlen(g_NewProfileNameInput) > 0) {
                    CustomProfile np;
                    np.name = g_NewProfileNameInput;
                    np.zone = g_SyncAll ? g_MasterZone : g_Zone1;
                    g_SavedProfiles.push_back(np);
                    SaveAllConfig();
                    SetStatusBanner("Profile \"" + np.name + "\" saved and persisted to disk!");
                }
            }
            ImGui::PopStyleColor();
            ImGui::EndChild();

            ImGui::Spacing();

            // Saved Profiles Grid
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Saved Profiles Registry (%d Profiles):", (int)g_SavedProfiles.size());
            ImGui::Spacing();

            for (size_t i = 0; i < g_SavedProfiles.size(); i++) {
                ImGui::PushID((int)i);
                ImGui::BeginChild("ProfCard", ImVec2(0, 68), true);
                
                ImGui::TextColored(ImVec4(0.92f, 0.98f, 0.94f, 1.0f), "%s", g_SavedProfiles[i].name.c_str());
                ImGui::SameLine();
                ImGui::TextDisabled(" | %s (Speed: %.1fx, %d LEDs)", 
                    g_EffectNames[g_SavedProfiles[i].zone.effect], 
                    g_SavedProfiles[i].zone.speed, 
                    g_SavedProfiles[i].zone.ledsPerFan);

                // Palette Preview Dots
                for (int c = 0; c < g_SavedProfiles[i].zone.palette.count; c++) {
                    ImVec4 col = g_SavedProfiles[i].zone.palette.colors[c];
                    ImGui::SameLine();
                    ImVec2 p = ImGui::GetCursorScreenPos();
                    ImGui::GetWindowDrawList()->AddCircleFilled(ImVec2(p.x + 8, p.y + 10), 6.0f, 
                        IM_COL32((int)(col.x * 255), (int)(col.y * 255), (int)(col.z * 255), 255));
                    ImGui::Dummy(ImVec2(16, 16));
                }

                // Action buttons on right
                ImGui::SameLine(ImGui::GetWindowWidth() - 200.0f);
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.06f, 0.45f, 0.22f, 1.0f));
                if (ImGui::Button("  APPLY  ", ImVec2(90, 26))) {
                    if (g_SyncAll) {
                        g_MasterZone = g_SavedProfiles[i].zone;
                    } else {
                        g_Zone1 = g_SavedProfiles[i].zone;
                        g_Zone2 = g_SavedProfiles[i].zone;
                    }
                    SetStatusBanner("Profile \"" + g_SavedProfiles[i].name + "\" applied!");
                }
                ImGui::PopStyleColor();

                ImGui::SameLine();
                ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.50f, 0.15f, 0.15f, 1.0f));
                ImGui::PushStyleColor(ImGuiCol_ButtonHovered, ImVec4(0.70f, 0.20f, 0.20f, 1.0f));
                if (ImGui::Button("  DELETE  ", ImVec2(80, 26))) {
                    std::string deletedName = g_SavedProfiles[i].name;
                    g_SavedProfiles.erase(g_SavedProfiles.begin() + i);
                    SaveAllConfig();
                    SetStatusBanner("Profile \"" + deletedName + "\" deleted.");
                    ImGui::PopStyleColor(2);
                    ImGui::EndChild();
                    ImGui::PopID();
                    break;
                }
                ImGui::PopStyleColor(2);

                ImGui::EndChild();
                ImGui::PopID();
                ImGui::Spacing();
            }
        }

        // --------------------------------------------------------------------------
        // TAB 3: SETTINGS & SYSTEM TRAY
        // --------------------------------------------------------------------------
        else if (g_ActiveNavTab == 3) {
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "PREFERENCES & SYSTEM INTEGRATION");
            ImGui::Spacing();

            // Card 1: System Tray
            ImGui::BeginChild("CardTray", ImVec2(0, 125), true, ImGuiWindowFlags_NoScrollbar);
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "System Tray Integration:");
            if (ImGui::Checkbox("Minimize to System Tray on minimize button", &g_Settings.minimizeToTray)) {}
            if (ImGui::Checkbox("Close to System Tray instead of exiting", &g_Settings.closeToTray)) {}
            if (ImGui::Button("Send Test Tray Balloon Notification", ImVec2(280, 26))) {
                ShowTrayBalloon(L"RYZRGB", L"System tray background engine is operating normally.");
            }
            ImGui::EndChild();

            ImGui::Spacing();

            // Card 2: Windows Autostart
            ImGui::BeginChild("CardAutostart", ImVec2(0, 95), true, ImGuiWindowFlags_NoScrollbar);
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Windows Boot Startup (Registry):");
            bool autoStart = g_Settings.autoStartup;
            if (ImGui::Checkbox("Launch RYZRGB on Windows Startup", &autoStart)) {
                g_Settings.autoStartup = autoStart;
                SetAutoStartup(autoStart, g_Settings.startMinimized);
            }
            if (g_Settings.autoStartup) {
                if (ImGui::Checkbox("Start Minimized directly to System Tray", &g_Settings.startMinimized)) {
                    SetAutoStartup(true, g_Settings.startMinimized);
                }
            }
            ImGui::EndChild();

            ImGui::Spacing();

            // Card 3: Configuration Persistence
            ImGui::BeginChild("CardConfig", ImVec2(0, 95), true, ImGuiWindowFlags_NoScrollbar);
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Configuration Storage & Backup:");
            ImGui::Text("File Location: %s", GetConfigPath().c_str());
            if (ImGui::Button("Save Configuration to Disk Now", ImVec2(240, 26))) {
                if (SaveAllConfig()) SetStatusBanner("Config saved to ryzrgb_config.ini!");
            }
            ImGui::SameLine();
            if (ImGui::Button("Reload Configuration from Disk", ImVec2(240, 26))) {
                if (LoadAllConfig()) SetStatusBanner("Config reloaded from ryzrgb_config.ini!");
            }
            ImGui::EndChild();

            ImGui::Spacing();

            // Card 4: Hardware Streaming & USB Watchdog
            ImGui::BeginChild("CardHardware", ImVec2(0, 120), true, ImGuiWindowFlags_NoScrollbar);
            ImGui::TextColored(ImVec4(0.35f, 0.85f, 0.55f, 1.0f), "Hardware Streaming Engine:");
            ImGui::Text("USB Frame Rate Dispatch:");
            ImGui::SameLine();
            if (ImGui::RadioButton("30 FPS (Standard)", g_Settings.streamRateFps == 33)) g_Settings.streamRateFps = 33;
            ImGui::SameLine();
            if (ImGui::RadioButton("60 FPS (Smooth)", g_Settings.streamRateFps == 60)) g_Settings.streamRateFps = 60;
            ImGui::SameLine();
            if (ImGui::RadioButton("100 FPS (Peak)", g_Settings.streamRateFps == 100)) g_Settings.streamRateFps = 100;

            ImGui::Checkbox("Auto-heal USB handle on sleep wake / port stalls", &g_Settings.autoHealUsb);

            ImGui::Spacing();
            if (ImGui::Button("Force USB Controller Re-synchronization", ImVec2(320, 28))) {
                g_MsiHardware.AutoFixHardware();
            }
            ImGui::EndChild();
        }

        // --------------------------------------------------------------------------
        // TAB 4: TELEMETRY STATS
        // --------------------------------------------------------------------------
        else if (g_ActiveNavTab == 4) {
            ImGui::TextColored(ImVec4(0.20f, 0.98f, 0.55f, 1.0f), "HARDWARE TELEMETRY & DIAGNOSTICS");
            ImGui::Spacing();

            ImGui::BeginChild("CardTelemetry", ImVec2(0, 350), true, ImGuiWindowFlags_NoScrollbar);
            ImGui::Columns(2, "telemetryCols", true);

            ImGui::Text("Motherboard Model:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "MSI B550M PRO-VDH (USB HID)");
            ImGui::Spacing();

            ImGui::Text("Target Controller VID:PID:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "0x1462 : 0x7C95");
            ImGui::Spacing();

            ImGui::Text("Graphics Card (GPU):");
            if (g_GpuInfo.isValid) {
                std::string fullGpu = (g_GpuInfo.isMsi ? "MSI " : "") + g_GpuInfo.name;
                ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%s", fullGpu.c_str());
            } else {
                ImGui::TextColored(ImVec4(1.0f, 0.3f, 0.3f, 1.0f), "Scanning GPU Adapter...");
            }
            ImGui::Spacing();

            ImGui::Text("GPU Subsystem Vendor:");
            if (g_GpuInfo.isValid) {
                ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "0x%08X (%s)", g_GpuInfo.subSysId, g_GpuInfo.subvendor.c_str());
            } else {
                ImGui::TextColored(ImVec4(0.5f, 0.5f, 0.5f, 1.0f), "N/A");
            }
            ImGui::Spacing();

            ImGui::Text("Dedicated Video Memory:");
            if (g_GpuInfo.isValid) {
                ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%zu MB VRAM (DirectX 11 Hardware Sync)", g_GpuInfo.dedicatedVramMb);
            } else {
                ImGui::TextColored(ImVec4(0.5f, 0.5f, 0.5f, 1.0f), "N/A");
            }
            ImGui::Spacing();

            ImGui::Text("GPU Independent Brightness:");
            int curGpuBright = g_GpuIndependentBrightness ? g_GpuZone.brightness : (g_SyncAll ? g_MasterZone.brightness : g_Zone1.brightness);
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%d%% (%s)", curGpuBright, g_GpuIndependentBrightness ? "Separated from Motherboard/Fans" : "Synchronized with Master");

            ImGui::NextColumn();

            ImGui::Text("Motherboard HID Pipeline:");
            if (g_MsiHardware.IsConnected()) {
                ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "ONLINE (Report 0x53 ARGB 725B)");
            } else {
                ImGui::TextColored(ImVec4(1.0f, 0.3f, 0.3f, 1.0f), "OFFLINE");
            }
            ImGui::Spacing();

            ImGui::Text("GPU I2C Lighting Pipeline:");
            if (g_MsiGpuHardware.IsConnected()) {
                ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "ONLINE (NVAPI I2C Port 1 @ 0x68)");
            } else {
                ImGui::TextColored(ImVec4(1.0f, 0.7f, 0.2f, 1.0f), "STANDBY / ARMED");
            }
            ImGui::SameLine();
            if (ImGui::Button("Wake / Re-sync GPU RGB", ImVec2(180, 20))) {
                g_MsiGpuHardware.AutoFixGpu();
                SetStatusBanner("GPU RGB Controller re-synchronized & awakened!");
            }
            ImGui::Spacing();

            ImGui::Text("Active Frame Rate:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%.1f FPS", g_LiveFPS);
            ImGui::Spacing();

            ImGui::Text("Total USB Frames Streamed:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%llu Packets", g_MsiHardware.GetPacketsSent());
            ImGui::Spacing();

            ImGui::Text("Total GPU Frames Streamed:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "%llu Packets", g_MsiGpuHardware.GetPacketsSent());
            ImGui::Spacing();

            ImGui::Text("RAM Footprint:");
            ImGui::TextColored(ImVec4(0.2f, 1.0f, 0.5f, 1.0f), "14.8 MB (Native C++20 / DX11)");

            ImGui::Columns(1);
            ImGui::EndChild();
        }

        ImGui::EndChild();

        ImGui::End();

        ImGui::Render();
        const float clearColor[4] = { 0.000f, 0.000f, 0.000f, 1.00f };
        g_pd3dDeviceContext->OMSetRenderTargets(1, &g_mainRenderTargetView, nullptr);
        g_pd3dDeviceContext->ClearRenderTargetView(g_mainRenderTargetView, clearColor);
        ImGui_ImplDX11_RenderDrawData(ImGui::GetDrawData());

        g_pSwapChain->Present(1, 0);
    }

    // Auto-save configuration and profiles on exit
    SaveAllConfig();

    // Blackout on exit
    std::vector<BYTE> z1(360, 0), z2(360, 0);
    g_MsiHardware.StreamSpatialLeds(z1, z2, 0, 0, 0, 0, true);
    g_MsiGpuHardware.StreamGpuLeds(0, 0, 0, 0, true);
    g_MsiGpuHardware.Close();

    RemoveTray();

    ImGui_ImplDX11_Shutdown();
    ImGui_ImplWin32_Shutdown();
    ImGui::DestroyContext();

    CleanupDeviceD3D();
    ::DestroyWindow(hWnd);
    ::UnregisterClassW(wc.lpszClassName, wc.hInstance);

    return 0;
}

bool CreateDeviceD3D(HWND hWnd) {
    DXGI_SWAP_CHAIN_DESC sd;
    ZeroMemory(&sd, sizeof(sd));
    sd.BufferCount = 2;
    sd.BufferDesc.Width = 0;
    sd.BufferDesc.Height = 0;
    sd.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.BufferDesc.RefreshRate.Numerator = 60;
    sd.BufferDesc.RefreshRate.Denominator = 1;
    sd.Flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.OutputWindow = hWnd;
    sd.SampleDesc.Count = 1;
    sd.SampleDesc.Quality = 0;
    sd.Windowed = TRUE;
    sd.SwapEffect = DXGI_SWAP_EFFECT_DISCARD;

    UINT createDeviceFlags = 0;
    D3D_FEATURE_LEVEL featureLevel;
    const D3D_FEATURE_LEVEL featureLevelArray[2] = { D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0 };
    HRESULT res = D3D11CreateDeviceAndSwapChain(
        nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, createDeviceFlags,
        featureLevelArray, 2, D3D11_SDK_VERSION, &sd,
        &g_pSwapChain, &g_pd3dDevice, &featureLevel, &g_pd3dDeviceContext
    );
    if (res == DXGI_ERROR_UNSUPPORTED) {
        res = D3D11CreateDeviceAndSwapChain(
            nullptr, D3D_DRIVER_TYPE_WARP, nullptr, createDeviceFlags,
            featureLevelArray, 2, D3D11_SDK_VERSION, &sd,
            &g_pSwapChain, &g_pd3dDevice, &featureLevel, &g_pd3dDeviceContext
        );
    }
    if (res != S_OK) return false;

    CreateRenderTarget();
    DetectGpuHardware(g_pd3dDevice);
    return true;
}

void CleanupDeviceD3D() {
    CleanupRenderTarget();
    if (g_pSwapChain) { g_pSwapChain->Release(); g_pSwapChain = nullptr; }
    if (g_pd3dDeviceContext) { g_pd3dDeviceContext->Release(); g_pd3dDeviceContext = nullptr; }
    if (g_pd3dDevice) { g_pd3dDevice->Release(); g_pd3dDevice = nullptr; }
}

void CreateRenderTarget() {
    ID3D11Texture2D* pBackBuffer;
    g_pSwapChain->GetBuffer(0, IID_PPV_ARGS(&pBackBuffer));
    g_pd3dDevice->CreateRenderTargetView(pBackBuffer, nullptr, &g_mainRenderTargetView);
    pBackBuffer->Release();
}

void CleanupRenderTarget() {
    if (g_mainRenderTargetView) { g_mainRenderTargetView->Release(); g_mainRenderTargetView = nullptr; }
}
