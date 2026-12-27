// Request the system touch keyboard on the thread that owns the game window.
#include "input_bridge.h"
#include <windows.h>
#include <inputpaneinterop.h>
#include <roapi.h>
#include <windows.ui.viewmanagement.h>
#include <wrl/client.h>
#include <wrl/wrappers/corewrappers.h>

namespace {
bool request_input_pane(HWND window, bool show) {
    using ABI::Windows::UI::ViewManagement::IInputPane2;
    using Microsoft::WRL::ComPtr;
    using Microsoft::WRL::Wrappers::HStringReference;
    ComPtr<IInputPaneInterop> factory;
    ComPtr<IInputPane2> pane;
    const HStringReference name(RuntimeClass_Windows_UI_ViewManagement_InputPane);
    if (FAILED(RoGetActivationFactory(name.Get(), IID_PPV_ARGS(&factory))) ||
        FAILED(factory->GetForWindow(window, IID_PPV_ARGS(&pane))))
        return false;
    boolean accepted = false;
    const auto status = show ? pane->TryShow(&accepted) : pane->TryHide(&accepted);
    return SUCCEEDED(status) && accepted;
}
} // namespace

void sync_input_pane(void *owner) {
    static thread_local bool editing = false;
    static thread_local bool requested = false;
    const bool open = band_name_editor_open();
    if (open == editing) return;
    editing = open;
    if (!open && !requested) return;

    const auto initialized = RoInitialize(RO_INIT_SINGLETHREADED);
    if (FAILED(initialized) && initialized != RPC_E_CHANGED_MODE) return;
    const bool accepted = request_input_pane(static_cast<HWND>(owner), open);
    if (SUCCEEDED(initialized)) RoUninitialize();
    requested = open && accepted;

}
