// =========================================================================================
// RYZRGB Studio Pro — Modern Standalone Setup Installer
// Architecture: Native C++20 / DirectX 11 / Dear ImGui / Win32 Shell API
// Payload: Self-contained resource extractor, registry registrar & shortcut engine
// =========================================================================================

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d11.h>
#include <dwmapi.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <shellapi.h>
#include <wrl/client.h>
#include <string>
#include <vector>
#include <thread>
#include <atomic>
#include <filesystem>
#include <fstream>

#include "imgui.h"
#include "backends/imgui_impl_win32.h"
#include "backends/imgui_impl_dx11.h"
#include "resource.h"
#include <wincodec.h>

#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "dwmapi.lib")
#pragma comment(lib, "shlwapi.lib")
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "advapi32.lib")
#pragma comment(lib, "windowscodecs.lib")

using Microsoft::WRL::ComPtr;
namespace fs = std::filesystem;

extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam);

// Global DX11 Resources
static ID3D11Device*            g_pd3dDevice = nullptr;
static ID3D11DeviceContext*     g_pd3dDeviceContext = nullptr;
static IDXGISwapChain*          g_pSwapChain = nullptr;
static ID3D11RenderTargetView*  g_mainRenderTargetView = nullptr;
static HWND                     g_hWnd = nullptr;
static HINSTANCE                g_hInstance = nullptr;
static ID3D11ShaderResourceView* g_pLogoTexture = nullptr;

// UI Layout & Constants
static const int WINDOW_WIDTH = 680;
static const int WINDOW_HEIGHT = 440;
static const int CORNER_RADIUS = 24; // 12px radius, 24px diameter

// Installer State Machine
enum class InstallPhase {
    Configuration,
    Installing,
    Completed,
    Failed
};

static InstallPhase g_Phase = InstallPhase::Configuration;
static float g_Progress = 0.0f;
static std::string g_StatusDetail = "Ready to install RYZ RGB.";
static std::string g_ErrorMessage = "";
static std::atomic<bool> g_InstallWorkerRunning{ false };

// Installation Options
static wchar_t g_InstallPath[MAX_PATH] = L"";
static bool g_OptDesktopShortcut = true;
static bool g_OptStartMenuShortcut = true;
static bool g_OptAutoStartup = true;
static bool g_OptLaunchAfter = true;

// Typography handles
static ImFont* fontMain = nullptr;
static ImFont* fontTitle = nullptr;
static ImFont* fontHeading = nullptr;
static ImFont* fontBadge = nullptr;

// Forward declarations
bool CreateDeviceD3D(HWND hWnd);
void CleanupDeviceD3D();
void CreateRenderTarget();
void CleanupRenderTarget();
LRESULT WINAPI WndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam);

// String helpers
std::string WideToUtf8(const std::wstring& wstr) {
    if (wstr.empty()) return std::string();
    int size_needed = WideCharToMultiByte(CP_UTF8, 0, &wstr[0], (int)wstr.size(), NULL, 0, NULL, NULL);
    std::string strTo(size_needed, 0);
    WideCharToMultiByte(CP_UTF8, 0, &wstr[0], (int)wstr.size(), &strTo[0], size_needed, NULL, NULL);
    return strTo;
}

std::wstring Utf8ToWide(const std::string& str) {
    if (str.empty()) return std::wstring();
    int size_needed = MultiByteToWideChar(CP_UTF8, 0, &str[0], (int)str.size(), NULL, 0);
    std::wstring wstrTo(size_needed, 0);
    MultiByteToWideChar(CP_UTF8, 0, &str[0], (int)str.size(), &wstrTo[0], size_needed);
    return wstrTo;
}

// Shell shortcut generator using COM IShellLink
bool CreateShellShortcut(const std::wstring& targetExe, const std::wstring& shortcutPath, const std::wstring& desc, const std::wstring& workDir) {
    ComPtr<IShellLinkW> psl;
    HRESULT hr = CoCreateInstance(CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&psl));
    if (FAILED(hr)) return false;

    psl->SetPath(targetExe.c_str());
    psl->SetDescription(desc.c_str());
    psl->SetWorkingDirectory(workDir.c_str());

    ComPtr<IPersistFile> ppf;
    hr = psl.As(&ppf);
    if (FAILED(hr)) return false;

    hr = ppf->Save(shortcutPath.c_str(), TRUE);
    return SUCCEEDED(hr);
}

// WIC texture loader from Memory buffer
bool LoadTextureFromPngMemory(ID3D11Device* device, const void* pData, DWORD dataSize, ID3D11ShaderResourceView** out_srv, int* out_width = nullptr, int* out_height = nullptr) {
    if (!device || !pData || dataSize == 0 || !out_srv) return false;
    *out_srv = nullptr;

    IWICImagingFactory* pFactory = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&pFactory));
    if (FAILED(hr)) return false;

    IWICStream* pStream = nullptr;
    hr = pFactory->CreateStream(&pStream);
    if (FAILED(hr)) { pFactory->Release(); return false; }

    hr = pStream->InitializeFromMemory((BYTE*)pData, dataSize);
    if (FAILED(hr)) { pStream->Release(); pFactory->Release(); return false; }

    IWICBitmapDecoder* pDecoder = nullptr;
    hr = pFactory->CreateDecoderFromStream(pStream, NULL, WICDecodeMetadataCacheOnDemand, &pDecoder);
    if (FAILED(hr)) { pStream->Release(); pFactory->Release(); return false; }

    IWICBitmapFrameDecode* pFrame = nullptr;
    hr = pDecoder->GetFrame(0, &pFrame);
    if (FAILED(hr)) { pDecoder->Release(); pStream->Release(); pFactory->Release(); return false; }

    IWICFormatConverter* pConverter = nullptr;
    hr = pFactory->CreateFormatConverter(&pConverter);
    if (FAILED(hr)) { pFrame->Release(); pDecoder->Release(); pStream->Release(); pFactory->Release(); return false; }

    hr = pConverter->Initialize(pFrame, GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, NULL, 0.0, WICBitmapPaletteTypeCustom);
    if (FAILED(hr)) { pConverter->Release(); pFrame->Release(); pDecoder->Release(); pStream->Release(); pFactory->Release(); return false; }

    UINT width = 0, height = 0;
    pConverter->GetSize(&width, &height);

    std::vector<BYTE> pixels(width * height * 4);
    hr = pConverter->CopyPixels(NULL, width * 4, (UINT)pixels.size(), pixels.data());
    pConverter->Release();
    pFrame->Release();
    pDecoder->Release();
    pStream->Release();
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

// WIC texture loader from file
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

// Extract embedded Win32 resource to physical destination file
bool ExtractResourceToFile(HINSTANCE hInst, int resId, const std::wstring& outPath) {
    HRSRC hRes = FindResourceW(hInst, MAKEINTRESOURCEW(resId), MAKEINTRESOURCEW(10));
    if (!hRes) return false;

    HGLOBAL hData = LoadResource(hInst, hRes);
    if (!hData) return false;

    DWORD resSize = SizeofResource(hInst, hRes);
    const void* pResData = LockResource(hData);
    if (!pResData || resSize == 0) return false;

    // Ensure parent directory exists
    fs::path p(outPath);
    if (p.has_parent_path()) {
        std::error_code ec;
        fs::create_directories(p.parent_path(), ec);
    }

    HANDLE hFile = CreateFileW(outPath.c_str(), GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (hFile == INVALID_HANDLE_VALUE) return false;

    DWORD bytesWritten = 0;
    BOOL bResult = WriteFile(hFile, pResData, resSize, &bytesWritten, NULL);
    CloseHandle(hFile);

    return (bResult && bytesWritten == resSize);
}

// Register in Windows "Installed Apps / Add-Remove Programs"
void RegisterUninstallEntry(const std::wstring& installDir, const std::wstring& exePath) {
    HKEY hKey;
    const wchar_t* subKey = L"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RYZRGB";
    if (RegCreateKeyExW(HKEY_CURRENT_USER, subKey, 0, NULL, 0, KEY_WRITE, NULL, &hKey, NULL) == ERROR_SUCCESS) {
        std::wstring displayName = L"RYZ RGB";
        std::wstring displayVersion = L"3.0.0";
        std::wstring publisher = L"R ! Y 4 Z";
        std::wstring uninstallStr = L"\"" + installDir + L"\\Uninstall.cmd\"";
        std::wstring iconPath = exePath + L",0";

        RegSetValueExW(hKey, L"DisplayName", 0, REG_SZ, (const BYTE*)displayName.c_str(), (DWORD)((displayName.size() + 1) * sizeof(wchar_t)));
        RegSetValueExW(hKey, L"DisplayVersion", 0, REG_SZ, (const BYTE*)displayVersion.c_str(), (DWORD)((displayVersion.size() + 1) * sizeof(wchar_t)));
        RegSetValueExW(hKey, L"Publisher", 0, REG_SZ, (const BYTE*)publisher.c_str(), (DWORD)((publisher.size() + 1) * sizeof(wchar_t)));
        RegSetValueExW(hKey, L"DisplayIcon", 0, REG_SZ, (const BYTE*)iconPath.c_str(), (DWORD)((iconPath.size() + 1) * sizeof(wchar_t)));
        RegSetValueExW(hKey, L"UninstallString", 0, REG_SZ, (const BYTE*)uninstallStr.c_str(), (DWORD)((uninstallStr.size() + 1) * sizeof(wchar_t)));
        RegSetValueExW(hKey, L"InstallLocation", 0, REG_SZ, (const BYTE*)installDir.c_str(), (DWORD)((installDir.size() + 1) * sizeof(wchar_t)));
        DWORD noModify = 1;
        RegSetValueExW(hKey, L"NoModify", 0, REG_DWORD, (const BYTE*)&noModify, sizeof(DWORD));
        RegSetValueExW(hKey, L"NoRepair", 0, REG_DWORD, (const BYTE*)&noModify, sizeof(DWORD));
        RegCloseKey(hKey);
    }
}

// Generate clean uninstall script
void WriteUninstallScript(const std::wstring& installDir) {
    std::wstring unPath = installDir + L"\\Uninstall.cmd";
    std::wofstream out(unPath);
    if (out.is_open()) {
        out << L"@echo off\n";
        out << L"echo ========================================================\n";
        out << L"echo  Uninstalling RYZ RGB...\n";
        out << L"echo ========================================================\n";
        out << L"taskkill /F /IM RYZRGB.exe >nul 2>&1\n";
        out << L"timeout /t 1 /nobreak >nul\n";
        out << L"reg delete \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RYZRGB\" /f >nul 2>&1\n";
        out << L"reg delete \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\" /v \"RYZRGB\" /f >nul 2>&1\n";
        out << L"del /q \"%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\RYZ RGB.lnk\" >nul 2>&1\n";
        out << L"del /q \"%USERPROFILE%\\Desktop\\RYZ RGB.lnk\" >nul 2>&1\n";
        out << L"cd ..\n";
        out << L"rmdir /s /q \"" << installDir << L"\" >nul 2>&1\n";
        out << L"echo RYZ RGB successfully removed.\n";
        out << L"timeout /t 2 >nul\n";
        out.close();
    }
}

// Background installer worker thread
void RunInstallationThread() {
    g_InstallWorkerRunning = true;
    g_Progress = 0.05f;
    g_StatusDetail = "Creating destination directories...";
    std::this_thread::sleep_for(std::chrono::milliseconds(180));

    std::wstring targetDir = g_InstallPath;
    std::error_code ec;
    fs::create_directories(targetDir, ec);
    fs::create_directories(targetDir + L"\\assets", ec);

    g_Progress = 0.20f;
    g_StatusDetail = "Extracting RYZRGB core engine (RYZRGB.exe)...";
    std::this_thread::sleep_for(std::chrono::milliseconds(220));

    std::wstring exeDest = targetDir + L"\\RYZRGB.exe";
    if (!ExtractResourceToFile(g_hInstance, IDR_PAYLOAD_EXE, exeDest)) {
        // Fallback: If running inside repository dev folder, copy directly
        if (fs::exists(L"RYZRGB.exe")) {
            fs::copy_file(L"RYZRGB.exe", exeDest, fs::copy_options::overwrite_existing, ec);
        } else if (fs::exists(L"../RYZRGB.exe")) {
            fs::copy_file(L"../RYZRGB.exe", exeDest, fs::copy_options::overwrite_existing, ec);
        }
    }

    g_Progress = 0.45f;
    g_StatusDetail = "Deploying typography assets (Nasalization & JetBrains Mono)...";
    std::this_thread::sleep_for(std::chrono::milliseconds(200));

    std::wstring fontMonoDest = targetDir + L"\\assets\\jetbrains_mono.ttf";
    std::wstring fontBoldDest = targetDir + L"\\assets\\jetbrains_mono_bold.ttf";
    std::wstring fontNasalDest = targetDir + L"\\assets\\nasalization.ttf";
    std::wstring logoDest = targetDir + L"\\assets\\logo.png";
    std::wstring iconDest = targetDir + L"\\assets\\app_icon.ico";

    if (!ExtractResourceToFile(g_hInstance, IDR_FONT_MONO, fontMonoDest)) {
        if (fs::exists(L"assets\\jetbrains_mono.ttf")) fs::copy_file(L"assets\\jetbrains_mono.ttf", fontMonoDest, fs::copy_options::overwrite_existing, ec);
        else if (fs::exists(L"../assets/jetbrains_mono.ttf")) fs::copy_file(L"../assets/jetbrains_mono.ttf", fontMonoDest, fs::copy_options::overwrite_existing, ec);
    }
    if (!ExtractResourceToFile(g_hInstance, IDR_FONT_BOLD, fontBoldDest)) {
        if (fs::exists(L"assets\\jetbrains_mono_bold.ttf")) fs::copy_file(L"assets\\jetbrains_mono_bold.ttf", fontBoldDest, fs::copy_options::overwrite_existing, ec);
        else if (fs::exists(L"../assets/jetbrains_mono_bold.ttf")) fs::copy_file(L"../assets/jetbrains_mono_bold.ttf", fontBoldDest, fs::copy_options::overwrite_existing, ec);
    }
    if (!ExtractResourceToFile(g_hInstance, IDR_FONT_NASAL, fontNasalDest)) {
        if (fs::exists(L"assets\\nasalization.ttf")) fs::copy_file(L"assets\\nasalization.ttf", fontNasalDest, fs::copy_options::overwrite_existing, ec);
        else if (fs::exists(L"../assets/nasalization.ttf")) fs::copy_file(L"../assets/nasalization.ttf", fontNasalDest, fs::copy_options::overwrite_existing, ec);
    }
    if (!ExtractResourceToFile(g_hInstance, IDR_LOGO_PNG, logoDest)) {
        if (fs::exists(L"assets\\logo.png")) fs::copy_file(L"assets\\logo.png", logoDest, fs::copy_options::overwrite_existing, ec);
        else if (fs::exists(L"../assets/logo.png")) fs::copy_file(L"../assets/logo.png", logoDest, fs::copy_options::overwrite_existing, ec);
    }
    if (!ExtractResourceToFile(g_hInstance, IDR_APP_ICON, iconDest)) {
        if (fs::exists(L"assets\\app_icon.ico")) fs::copy_file(L"assets\\app_icon.ico", iconDest, fs::copy_options::overwrite_existing, ec);
        else if (fs::exists(L"../assets/app_icon.ico")) fs::copy_file(L"../assets/app_icon.ico", iconDest, fs::copy_options::overwrite_existing, ec);
    }

    g_Progress = 0.65f;
    g_StatusDetail = "Initializing default hardware configuration profile...";
    std::this_thread::sleep_for(std::chrono::milliseconds(180));

    std::wstring configDest = targetDir + L"\\ryzrgb_config.ini";
    if (!fs::exists(configDest)) {
        if (!ExtractResourceToFile(g_hInstance, IDR_CONFIG_INI, configDest)) {
            if (fs::exists(L"ryzrgb_config.ini")) fs::copy_file(L"ryzrgb_config.ini", configDest, fs::copy_options::overwrite_existing, ec);
            else if (fs::exists(L"../ryzrgb_config.ini")) fs::copy_file(L"../ryzrgb_config.ini", configDest, fs::copy_options::overwrite_existing, ec);
        }
    }

    g_Progress = 0.75f;
    g_StatusDetail = "Registering Windows shell shortcuts & uninstall hooks...";
    std::this_thread::sleep_for(std::chrono::milliseconds(200));

    // Register Windows Add/Remove programs entry
    RegisterUninstallEntry(targetDir, exeDest);
    WriteUninstallScript(targetDir);

    // Desktop Shortcut
    if (g_OptDesktopShortcut) {
        wchar_t desktopPath[MAX_PATH] = { 0 };
        if (SUCCEEDED(SHGetFolderPathW(NULL, CSIDL_DESKTOPDIRECTORY, NULL, 0, desktopPath))) {
            std::wstring shortcutFile = std::wstring(desktopPath) + L"\\RYZ RGB.lnk";
            CreateShellShortcut(exeDest, shortcutFile, L"Ultra-Lightweight C++20 RGB Suite", targetDir);
        }
    }

    // Start Menu Shortcut
    if (g_OptStartMenuShortcut) {
        wchar_t programsPath[MAX_PATH] = { 0 };
        if (SUCCEEDED(SHGetFolderPathW(NULL, CSIDL_PROGRAMS, NULL, 0, programsPath))) {
            std::wstring shortcutFile = std::wstring(programsPath) + L"\\RYZ RGB.lnk";
            CreateShellShortcut(exeDest, shortcutFile, L"Ultra-Lightweight C++20 RGB Suite", targetDir);
        }
    }

    // Windows Startup Registry Key
    if (g_OptAutoStartup) {
        HKEY hKey;
        if (RegOpenKeyExW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_SET_VALUE, &hKey) == ERROR_SUCCESS) {
            std::wstring runCmd = L"\"" + exeDest + L"\" --minimized";
            RegSetValueExW(hKey, L"RYZRGB", 0, REG_SZ, (const BYTE*)runCmd.c_str(), (DWORD)((runCmd.size() + 1) * sizeof(wchar_t)));
            RegCloseKey(hKey);
        }
    }

    g_Progress = 1.0f;
    g_StatusDetail = "Installation successfully completed.";
    std::this_thread::sleep_for(std::chrono::milliseconds(250));

    g_Phase = InstallPhase::Completed;
    g_InstallWorkerRunning = false;
}

// Directory Browser Dialog wrapper
void OpenFolderBrowser() {
    BROWSEINFOW bi = { 0 };
    bi.hwndOwner = g_hWnd;
    bi.lpszTitle = L"Select Installation Destination Folder:";
    bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    PIDLIST_ABSOLUTE pidl = SHBrowseForFolderW(&bi);
    if (pidl != NULL) {
        wchar_t path[MAX_PATH];
        if (SHGetPathFromIDListW(pidl, path)) {
            wcscpy_s(g_InstallPath, path);
            if (PathAppendW(g_InstallPath, L"RYZRGB")) {
                // Appended
            }
        }
        CoTaskMemFree(pidl);
    }
}

// Titlebar Button with hover glow
bool DrawTitlebarButton(const char* id, const ImVec2& pos, const ImVec2& size, bool isClose) {
    ImDrawList* draw = ImGui::GetWindowDrawList();
    ImGuiIO& io = ImGui::GetIO();

    bool hovered = io.MousePos.x >= pos.x && io.MousePos.x <= (pos.x + size.x) &&
                   io.MousePos.y >= pos.y && io.MousePos.y <= (pos.y + size.y);
    bool clicked = hovered && ImGui::IsMouseClicked(0);

    ImU32 symbolCol = hovered ? (isClose ? IM_COL32(255, 75, 75, 255) : IM_COL32(16, 185, 129, 255))
                              : IM_COL32(130, 140, 155, 200);

    float cx = pos.x + size.x * 0.5f;
    float cy = pos.y + size.y * 0.5f;

    if (isClose) {
        float arm = 4.5f;
        draw->AddLine(ImVec2(cx - arm, cy - arm), ImVec2(cx + arm, cy + arm), symbolCol, 1.8f);
        draw->AddLine(ImVec2(cx + arm, cy - arm), ImVec2(cx - arm, cy + arm), symbolCol, 1.8f);
    } else {
        float arm = 5.0f;
        draw->AddLine(ImVec2(cx - arm, cy), ImVec2(cx + arm, cy), symbolCol, 1.8f);
    }

    return clicked;
}

// Apply OLED Black & Emerald Theme
void ApplyOledEmeraldTheme() {
    ImGuiStyle& style = ImGui::GetStyle();
    style.WindowRounding = 12.0f;
    style.ChildRounding = 8.0f;
    style.FrameRounding = 6.0f;
    style.PopupRounding = 8.0f;
    style.ScrollbarRounding = 6.0f;
    style.GrabRounding = 6.0f;
    style.TabRounding = 6.0f;

    style.WindowBorderSize = 1.0f;
    style.FrameBorderSize = 1.0f;
    style.ChildBorderSize = 1.0f;
    style.PopupBorderSize = 1.0f;

    style.WindowPadding = ImVec2(16.0f, 16.0f);
    style.FramePadding = ImVec2(10.0f, 6.0f);
    style.ItemSpacing = ImVec2(10.0f, 8.0f);

    ImVec4* colors = style.Colors;
    colors[ImGuiCol_WindowBg]             = ImVec4(0.027f, 0.027f, 0.031f, 1.00f); // #070708 OLED Black
    colors[ImGuiCol_ChildBg]              = ImVec4(0.045f, 0.045f, 0.052f, 0.95f); // Deep card fill
    colors[ImGuiCol_Border]               = ImVec4(0.12f, 0.14f, 0.16f, 0.65f);   // Subtle outline
    colors[ImGuiCol_BorderShadow]         = ImVec4(0.00f, 0.00f, 0.00f, 0.00f);

    colors[ImGuiCol_Text]                 = ImVec4(0.92f, 0.95f, 0.98f, 1.00f);
    colors[ImGuiCol_TextDisabled]         = ImVec4(0.40f, 0.44f, 0.48f, 1.00f);

    colors[ImGuiCol_FrameBg]              = ImVec4(0.06f, 0.07f, 0.08f, 1.00f);
    colors[ImGuiCol_FrameBgHovered]       = ImVec4(0.09f, 0.11f, 0.13f, 1.00f);
    colors[ImGuiCol_FrameBgActive]        = ImVec4(0.11f, 0.13f, 0.16f, 1.00f);

    colors[ImGuiCol_Button]               = ImVec4(0.063f, 0.725f, 0.506f, 0.20f); // Emerald tinted
    colors[ImGuiCol_ButtonHovered]        = ImVec4(0.063f, 0.725f, 0.506f, 0.45f);
    colors[ImGuiCol_ButtonActive]         = ImVec4(0.063f, 0.725f, 0.506f, 0.70f);

    colors[ImGuiCol_CheckMark]            = ImVec4(0.063f, 0.850f, 0.550f, 1.00f); // Glowing emerald
    colors[ImGuiCol_SliderGrab]           = ImVec4(0.063f, 0.725f, 0.506f, 1.00f);
    colors[ImGuiCol_SliderGrabActive]     = ImVec4(0.000f, 0.900f, 0.600f, 1.00f);

    colors[ImGuiCol_PlotHistogram]        = ImVec4(0.063f, 0.850f, 0.550f, 1.00f);
    colors[ImGuiCol_PlotHistogramHovered] = ImVec4(0.000f, 1.000f, 0.650f, 1.00f);
}

// Entry Point
int WINAPI wWinMain(HINSTANCE hInstance, HINSTANCE hPrevInstance, LPWSTR lpCmdLine, int nShowCmd) {
    g_hInstance = hInstance;
    CoInitialize(NULL);

    // Initialize Default Target Directory: %LOCALAPPDATA%\Programs\RYZRGB
    wchar_t localAppPath[MAX_PATH] = { 0 };
    if (SUCCEEDED(SHGetFolderPathW(NULL, CSIDL_LOCAL_APPDATA, NULL, 0, localAppPath))) {
        swprintf_s(g_InstallPath, L"%s\\Programs\\RYZRGB", localAppPath);
    } else {
        wcscpy_s(g_InstallPath, L"C:\\Program Files\\RYZRGB");
    }

    // Check for Silent / Automated Command Line switches
    std::wstring cmdArgs(lpCmdLine);
    if (cmdArgs.find(L"/S") != std::wstring::npos || cmdArgs.find(L"/SILENT") != std::wstring::npos) {
        RunInstallationThread();
        if (g_OptLaunchAfter) {
            std::wstring exeDest = std::wstring(g_InstallPath) + L"\\RYZRGB.exe";
            ShellExecuteW(NULL, L"open", exeDest.c_str(), NULL, g_InstallPath, SW_SHOWNORMAL);
        }
        CoUninitialize();
        return 0;
    }

    // Load Application Icon
    HICON hAppIcon = (HICON)LoadImageW(hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR);
    if (!hAppIcon) hAppIcon = (HICON)LoadImageW(NULL, L"assets/app_icon.ico", IMAGE_ICON, 32, 32, LR_LOADFROMFILE);
    HICON hAppIconSm = (HICON)LoadImageW(hInstance, MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
    if (!hAppIconSm) hAppIconSm = (HICON)LoadImageW(NULL, L"assets/app_icon.ico", IMAGE_ICON, 16, 16, LR_LOADFROMFILE);

    // Register Window Class with DWM borderless properties
    WNDCLASSEXW wc = { sizeof(wc), CS_CLASSDC, WndProc, 0L, 0L, hInstance, hAppIcon, NULL, NULL, NULL, L"RYZRGB_Installer_Class", hAppIconSm };
    RegisterClassExW(&wc);

    int scrW = GetSystemMetrics(SM_CXSCREEN);
    int scrH = GetSystemMetrics(SM_CYSCREEN);
    int posX = (scrW - WINDOW_WIDTH) / 2;
    int posY = (scrH - WINDOW_HEIGHT) / 2;

    g_hWnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        wc.lpszClassName,
        L"RYZ RGB Setup",
        WS_POPUP | WS_VISIBLE | WS_MINIMIZEBOX,
        posX, posY, WINDOW_WIDTH, WINDOW_HEIGHT,
        NULL, NULL, wc.hInstance, NULL
    );

    if (!g_hWnd) return 1;

    if (hAppIcon) SendMessageW(g_hWnd, WM_SETICON, ICON_BIG, (LPARAM)hAppIcon);
    if (hAppIconSm) SendMessageW(g_hWnd, WM_SETICON, ICON_SMALL, (LPARAM)hAppIconSm);

    // Apply Hardware Rounded Region Clipping (Eliminates black corner wedges)
    HRGN hRgn = CreateRoundRectRgn(0, 0, WINDOW_WIDTH + 1, WINDOW_HEIGHT + 1, CORNER_RADIUS, CORNER_RADIUS);
    SetWindowRgn(g_hWnd, hRgn, TRUE);

    DWM_WINDOW_CORNER_PREFERENCE cornerPref = DWMWCP_DONOTROUND;
    DwmSetWindowAttribute(g_hWnd, DWMWA_WINDOW_CORNER_PREFERENCE, &cornerPref, sizeof(cornerPref));

    if (!CreateDeviceD3D(g_hWnd)) {
        CleanupDeviceD3D();
        UnregisterClassW(wc.lpszClassName, wc.hInstance);
        return 1;
    }

    // Load Neon RZ Cyberpunk Emblem as GPU texture (from embedded resource or file)
    HRSRC hLogoRes = FindResourceW(hInstance, MAKEINTRESOURCEW(IDR_LOGO_PNG), MAKEINTRESOURCEW(10));
    if (hLogoRes) {
        HGLOBAL hData = LoadResource(hInstance, hLogoRes);
        if (hData) {
            DWORD sz = SizeofResource(hInstance, hLogoRes);
            const void* ptr = LockResource(hData);
            if (ptr && sz > 0) {
                LoadTextureFromPngMemory(g_pd3dDevice, ptr, sz, &g_pLogoTexture);
            }
        }
    }
    if (!g_pLogoTexture) {
        LoadTextureFromPngFile(g_pd3dDevice, L"assets/logo.png", &g_pLogoTexture);
    }
    if (!g_pLogoTexture) {
        LoadTextureFromPngFile(g_pd3dDevice, L"../assets/logo.png", &g_pLogoTexture);
    }

    ShowWindow(g_hWnd, SW_SHOWDEFAULT);
    UpdateWindow(g_hWnd);

    // Initialize ImGui
    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO();
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    io.IniFilename = nullptr; // Stateless installer

    ApplyOledEmeraldTheme();

    ImGui_ImplWin32_Init(g_hWnd);
    ImGui_ImplDX11_Init(g_pd3dDevice, g_pd3dDeviceContext);

    // Load Fonts: JetBrains Mono (Primary body) and Nasalization (Brand Mark)
    fontMain = io.Fonts->AddFontFromFileTTF("assets/jetbrains_mono.ttf", 13.5f);
    if (!fontMain) fontMain = io.Fonts->AddFontFromFileTTF("../assets/jetbrains_mono.ttf", 13.5f);
    if (!fontMain) fontMain = io.Fonts->AddFontDefault();

    fontTitle = io.Fonts->AddFontFromFileTTF("assets/nasalization.ttf", 20.0f);
    if (!fontTitle) fontTitle = io.Fonts->AddFontFromFileTTF("../assets/nasalization.ttf", 20.0f);
    if (!fontTitle) fontTitle = fontMain;

    fontHeading = io.Fonts->AddFontFromFileTTF("assets/jetbrains_mono_bold.ttf", 15.0f);
    if (!fontHeading) fontHeading = io.Fonts->AddFontFromFileTTF("../assets/jetbrains_mono_bold.ttf", 15.0f);
    if (!fontHeading) fontHeading = fontMain;

    fontBadge = io.Fonts->AddFontFromFileTTF("assets/jetbrains_mono.ttf", 11.0f);
    if (!fontBadge) fontBadge = fontMain;

    MSG msg;
    ZeroMemory(&msg, sizeof(msg));
    bool running = true;

    while (running && msg.message != WM_QUIT) {
        if (PeekMessage(&msg, NULL, 0U, 0U, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessage(&msg);
            continue;
        }

        ImGui_ImplDX11_NewFrame();
        ImGui_ImplWin32_NewFrame();
        ImGui::NewFrame();

        // Fixed full-window Canvas
        ImGui::SetNextWindowPos(ImVec2(0, 0));
        ImGui::SetNextWindowSize(ImVec2((float)WINDOW_WIDTH, (float)WINDOW_HEIGHT));
        ImGuiWindowFlags winFlags = ImGuiWindowFlags_NoTitleBar | ImGuiWindowFlags_NoResize |
                                   ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoCollapse |
                                   ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoSavedSettings;

        ImGui::Begin("##InstallerRoot", nullptr, winFlags);

        // --- Custom Modern Borderless Titlebar ---
        ImDrawList* draw = ImGui::GetWindowDrawList();
        float titleBarHeight = 46.0f;
        draw->AddRectFilled(ImVec2(0, 0), ImVec2((float)WINDOW_WIDTH, titleBarHeight), IM_COL32(11, 13, 16, 255), 12.0f, ImDrawFlags_RoundCornersTop);
        draw->AddLine(ImVec2(0, titleBarHeight), ImVec2((float)WINDOW_WIDTH, titleBarHeight), IM_COL32(30, 36, 44, 200), 1.0f);

        // Title Branding: Logo + Nasalization "RYZ RGB" + Green Dot + Monospace Subtitle
        float brandStartX = 18.0f;
        float brandCenterY = titleBarHeight * 0.5f;

        if (g_pLogoTexture) {
            draw->AddImage((ImTextureID)g_pLogoTexture, ImVec2(brandStartX, brandCenterY - 12.0f), ImVec2(brandStartX + 24.0f, brandCenterY + 12.0f));
            brandStartX += 32.0f;
        }

        ImGui::PushFont(fontTitle);
        ImVec2 titleSize = ImGui::CalcTextSize("RYZ RGB");
        draw->AddText(ImVec2(brandStartX, brandCenterY - titleSize.y * 0.5f), IM_COL32(245, 248, 252, 255), "RYZ RGB");
        ImGui::PopFont();

        float dotX = brandStartX + titleSize.x + 8.0f;
        draw->AddCircleFilled(ImVec2(dotX, brandCenterY), 3.0f, IM_COL32(16, 185, 129, 255));

        ImGui::PushFont(fontBadge);
        const char* setupBadge = "SETUP V3.0";
        draw->AddText(ImVec2(dotX + 8.0f, brandCenterY - 6.0f), IM_COL32(16, 185, 129, 230), setupBadge);
        ImGui::PopFont();

        // Titlebar Window Controls (Minimize & Close)
        float btnW = 32.0f; float btnH = 32.0f;
        float closeBtnX = (float)WINDOW_WIDTH - 42.0f;
        float minBtnX = closeBtnX - 36.0f;
        float btnY = (titleBarHeight - btnH) * 0.5f;

        if (DrawTitlebarButton("##min", ImVec2(minBtnX, btnY), ImVec2(btnW, btnH), false)) {
            ShowWindow(g_hWnd, SW_MINIMIZE);
        }
        if (DrawTitlebarButton("##close", ImVec2(closeBtnX, btnY), ImVec2(btnW, btnH), true)) {
            running = false;
        }

        ImGui::SetCursorPosY(titleBarHeight + 14.0f);

        // --- Main Body Pages Based on Phase ---
        if (g_Phase == InstallPhase::Configuration) {
            // Welcome Header
            ImGui::PushFont(fontHeading);
            ImGui::TextColored(ImVec4(0.063f, 0.850f, 0.550f, 1.0f), "High-Performance C++20 RGB Suite Setup");
            ImGui::PopFont();

            ImGui::TextColored(ImVec4(0.60f, 0.65f, 0.70f, 1.0f),
                "Installs standalone RYZ RGB with zero background telemetry, direct USB HID\n"
                "hardware streaming, 360-degree vector waves, audio reactivity, and ambient mirroring.");

            ImGui::Spacing();
            ImGui::Separator();
            ImGui::Spacing();

            // Target Installation Folder Selection
            ImGui::TextColored(ImVec4(0.85f, 0.88f, 0.92f, 1.0f), "Installation Destination Directory:");
            
            static char pathBuf[MAX_PATH];
            std::string pathUtf8 = WideToUtf8(g_InstallPath);
            strcpy_s(pathBuf, pathUtf8.c_str());

            ImGui::PushItemWidth((float)WINDOW_WIDTH - 150.0f);
            if (ImGui::InputText("##InstallPath", pathBuf, sizeof(pathBuf))) {
                std::wstring updated = Utf8ToWide(pathBuf);
                wcscpy_s(g_InstallPath, updated.c_str());
            }
            ImGui::PopItemWidth();

            ImGui::SameLine();
            if (ImGui::Button("Browse...", ImVec2(100.0f, 0.0f))) {
                OpenFolderBrowser();
            }

            ImGui::TextColored(ImVec4(0.40f, 0.45f, 0.50f, 1.0f), "Space required: 15.4 MB · Fast zero-dependency native install");

            ImGui::Spacing();
            ImGui::Separator();
            ImGui::Spacing();

            // Integration Options
            ImGui::TextColored(ImVec4(0.85f, 0.88f, 0.92f, 1.0f), "Integration Preferences:");
            ImGui::Checkbox("Create Desktop Shortcut", &g_OptDesktopShortcut);
            ImGui::SameLine(320.0f);
            ImGui::Checkbox("Add to Start Menu", &g_OptStartMenuShortcut);

            ImGui::Checkbox("Start automatically when Windows boots (Minimized to Tray)", &g_OptAutoStartup);
            ImGui::Checkbox("Launch RYZ RGB immediately after install", &g_OptLaunchAfter);

            ImGui::SetCursorPosY((float)WINDOW_HEIGHT - 65.0f);
            ImGui::Separator();
            ImGui::SetCursorPosY((float)WINDOW_HEIGHT - 50.0f);

            // Cancel Button
            if (ImGui::Button("Cancel", ImVec2(100.0f, 34.0f))) {
                running = false;
            }

            // Primary Emerald Action Button
            ImGui::SameLine((float)WINDOW_WIDTH - 170.0f);
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.063f, 0.725f, 0.506f, 0.85f));
            ImGui::PushStyleColor(ImGuiCol_ButtonHovered, ImVec4(0.063f, 0.850f, 0.550f, 1.00f));
            ImGui::PushStyleColor(ImGuiCol_ButtonActive, ImVec4(0.000f, 0.950f, 0.600f, 1.00f));
            ImGui::PushStyleColor(ImGuiCol_Text, ImVec4(0.02f, 0.05f, 0.03f, 1.00f)); // Crisp dark text
            ImGui::PushFont(fontHeading);

            if (ImGui::Button("INSTALL NOW", ImVec2(150.0f, 34.0f))) {
                g_Phase = InstallPhase::Installing;
                std::thread(RunInstallationThread).detach();
            }

            ImGui::PopFont();
            ImGui::PopStyleColor(4);

        } else if (g_Phase == InstallPhase::Installing) {
            // Installation Progress View
            ImGui::SetCursorPosY(110.0f);
            ImGui::PushFont(fontHeading);
            ImGui::TextColored(ImVec4(0.063f, 0.850f, 0.550f, 1.0f), "Deploying RYZ RGB...");
            ImGui::PopFont();

            ImGui::Spacing();
            ImGui::TextColored(ImVec4(0.70f, 0.75f, 0.80f, 1.0f), "%s", g_StatusDetail.c_str());
            ImGui::Spacing();

            // Sleek Glowing Emerald Progress Bar
            ImGui::ProgressBar(g_Progress, ImVec2((float)WINDOW_WIDTH - 32.0f, 22.0f), "");

            float pct = g_Progress * 100.0f;
            char pctStr[32];
            sprintf_s(pctStr, "%.0f%% Completed", pct);
            ImGui::SetCursorPosY(200.0f);
            ImGui::TextColored(ImVec4(0.45f, 0.50f, 0.55f, 1.0f), "%s", pctStr);

        } else if (g_Phase == InstallPhase::Completed) {
            // Completion View
            ImGui::SetCursorPosY(100.0f);

            // Vector Emerald Success Badge
            float cx = (float)WINDOW_WIDTH * 0.5f;
            draw->AddCircleFilled(ImVec2(cx, 130.0f), 28.0f, IM_COL32(16, 185, 129, 35));
            draw->AddCircle(ImVec2(cx, 130.0f), 28.0f, IM_COL32(16, 185, 129, 255), 32, 2.0f);
            // Checkmark lines
            draw->AddLine(ImVec2(cx - 11.0f, 130.0f), ImVec2(cx - 3.0f, 138.0f), IM_COL32(16, 185, 129, 255), 2.5f);
            draw->AddLine(ImVec2(cx - 3.0f, 138.0f), ImVec2(cx + 12.0f, 122.0f), IM_COL32(16, 185, 129, 255), 2.5f);

            ImGui::SetCursorPosY(180.0f);
            ImGui::PushFont(fontHeading);
            const char* compHead = "Installation Complete!";
            float compW = ImGui::CalcTextSize(compHead).x;
            ImGui::SetCursorPosX((WINDOW_WIDTH - compW) * 0.5f);
            ImGui::TextColored(ImVec4(0.92f, 0.95f, 0.98f, 1.0f), "%s", compHead);
            ImGui::PopFont();

            const char* compDesc = "RYZ RGB has been deployed and registered on your system.";
            float descW = ImGui::CalcTextSize(compDesc).x;
            ImGui::SetCursorPosX((WINDOW_WIDTH - descW) * 0.5f);
            ImGui::TextColored(ImVec4(0.60f, 0.65f, 0.70f, 1.0f), "%s", compDesc);

            ImGui::SetCursorPosY((float)WINDOW_HEIGHT - 65.0f);
            ImGui::Separator();
            ImGui::SetCursorPosY((float)WINDOW_HEIGHT - 50.0f);

            if (ImGui::Button("Close", ImVec2(100.0f, 34.0f))) {
                running = false;
            }

            ImGui::SameLine((float)WINDOW_WIDTH - 180.0f);
            ImGui::PushStyleColor(ImGuiCol_Button, ImVec4(0.063f, 0.725f, 0.506f, 0.85f));
            ImGui::PushStyleColor(ImGuiCol_ButtonHovered, ImVec4(0.063f, 0.850f, 0.550f, 1.00f));
            ImGui::PushStyleColor(ImGuiCol_ButtonActive, ImVec4(0.000f, 0.950f, 0.600f, 1.00f));
            ImGui::PushStyleColor(ImGuiCol_Text, ImVec4(0.02f, 0.05f, 0.03f, 1.00f));
            ImGui::PushFont(fontHeading);

            if (ImGui::Button("LAUNCH RYZ RGB", ImVec2(160.0f, 34.0f))) {
                std::wstring exeDest = std::wstring(g_InstallPath) + L"\\RYZRGB.exe";
                ShellExecuteW(NULL, L"open", exeDest.c_str(), NULL, g_InstallPath, SW_SHOWNORMAL);
                running = false;
            }

            ImGui::PopFont();
            ImGui::PopStyleColor(4);
        }

        ImGui::End();

        // Render Frame
        ImGui::Render();
        const float clear_color_with_alpha[4] = { 0.027f, 0.027f, 0.031f, 1.00f };
        g_pd3dDeviceContext->OMSetRenderTargets(1, &g_mainRenderTargetView, NULL);
        g_pd3dDeviceContext->ClearRenderTargetView(g_mainRenderTargetView, clear_color_with_alpha);
        ImGui_ImplDX11_RenderDrawData(ImGui::GetDrawData());

        g_pSwapChain->Present(1, 0); // VSync 60 FPS
    }

    // Cleanup
    ImGui_ImplDX11_Shutdown();
    ImGui_ImplWin32_Shutdown();
    ImGui::DestroyContext();

    CleanupDeviceD3D();
    DestroyWindow(g_hWnd);
    UnregisterClassW(wc.lpszClassName, wc.hInstance);
    CoUninitialize();

    return 0;
}

// Window Procedure: Handles Custom Titlebar Dragging
LRESULT WINAPI WndProc(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    if (ImGui_ImplWin32_WndProcHandler(hWnd, msg, wParam, lParam))
        return true;

    switch (msg) {
        case WM_NCHITTEST: {
            POINT pt = { (short)LOWORD(lParam), (short)HIWORD(lParam) };
            ScreenToClient(hWnd, &pt);

            // Top titlebar drag area (height 46px, avoiding top-right minimize/close controls)
            if (pt.y < 46 && pt.x < (WINDOW_WIDTH - 85)) {
                return HTCAPTION;
            }
            return HTCLIENT;
        }

        case WM_SIZE:
            if (g_pd3dDevice != NULL && wParam != SIZE_MINIMIZED) {
                CleanupRenderTarget();
                g_pSwapChain->ResizeBuffers(0, (UINT)LOWORD(lParam), (UINT)HIWORD(lParam), DXGI_FORMAT_UNKNOWN, 0);
                CreateRenderTarget();
            }
            return 0;

        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
    }

    return DefWindowProcW(hWnd, msg, wParam, lParam);
}

// DX11 Device Helper Functions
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
        NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, createDeviceFlags,
        featureLevelArray, 2, D3D11_SDK_VERSION, &sd,
        &g_pSwapChain, &g_pd3dDevice, &featureLevel, &g_pd3dDeviceContext
    );

    if (res == DXGI_ERROR_UNSUPPORTED) {
        res = D3D11CreateDeviceAndSwapChain(
            NULL, D3D_DRIVER_TYPE_WARP, NULL, createDeviceFlags,
            featureLevelArray, 2, D3D11_SDK_VERSION, &sd,
            &g_pSwapChain, &g_pd3dDevice, &featureLevel, &g_pd3dDeviceContext
        );
    }
    if (res != S_OK) return false;

    CreateRenderTarget();
    return true;
}

void CleanupDeviceD3D() {
    CleanupRenderTarget();
    if (g_pSwapChain) { g_pSwapChain->Release(); g_pSwapChain = nullptr; }
    if (g_pd3dDeviceContext) { g_pd3dDeviceContext->Release(); g_pd3dDeviceContext = nullptr; }
    if (g_pd3dDevice) { g_pd3dDevice->Release(); g_pd3dDevice = nullptr; }
}

void CreateRenderTarget() {
    ID3D11Texture2D* pBackBuffer = nullptr;
    g_pSwapChain->GetBuffer(0, IID_PPV_ARGS(&pBackBuffer));
    if (pBackBuffer) {
        g_pd3dDevice->CreateRenderTargetView(pBackBuffer, NULL, &g_mainRenderTargetView);
        pBackBuffer->Release();
    }
}

void CleanupRenderTarget() {
    if (g_mainRenderTargetView) {
        g_mainRenderTargetView->Release();
        g_mainRenderTargetView = nullptr;
    }
}
