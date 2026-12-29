// Direct D3D12 ABI adapter. The renderer owns the command list and all
// textures. Context destruction happens only after the frame fence.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d12.h>
#include <cstdio>
#include <cstring>
#include <new>
#ifdef BAND_DLSS_ROOT
#include "nvsdk_ngx_helpers.h"
#endif
#ifdef BAND_FSR_DLL
#include "upscalers/include/ffx_upscale.h"
#include "api/include/dx12/ffx_api_dx12.h"
#endif

struct BandReconstruction {
    ID3D12Device *device;
    unsigned width, height;
    unsigned render_width{}, render_height{}, profile{};
#ifdef BAND_DLSS_ROOT
    NVSDK_NGX_Handle *feature{};
    NVSDK_NGX_Parameter *parameters{}, *capabilities{};
    NVSDK_NGX_FeatureCommonInfo info{};
    const wchar_t *paths[1]{BAND_DLSS_ROOT};
    bool initialized{};

    static constexpr NVSDK_NGX_PerfQuality_Value modes[] = {
        NVSDK_NGX_PerfQuality_Value_DLAA, NVSDK_NGX_PerfQuality_Value_MaxQuality,
        NVSDK_NGX_PerfQuality_Value_Balanced, NVSDK_NGX_PerfQuality_Value_MaxPerf
    };

    bool dlss_extent(unsigned mode, unsigned *w, unsigned *h) {
        unsigned max_w{}, max_h{}, min_w{}, min_h{};
        float sharpness{};
        const auto result = NGX_DLSS_GET_OPTIMAL_SETTINGS(capabilities, width, height, modes[mode],
            w, h, &max_w, &max_h, &min_w, &min_h, &sharpness);
        return NVSDK_NGX_SUCCEED(result);
    }
    bool open_dlss() {
        if (GetFileAttributesW(BAND_DLSS_ROOT L"/nvngx_dlss.dll") == INVALID_FILE_ATTRIBUTES) return false;
        info.PathListInfo = {paths, 1};
        initialized = NVSDK_NGX_SUCCEED(NVSDK_NGX_D3D12_Init_with_ProjectID(
            "a4801a58-1835-4398-9774-30227119a0af", NVSDK_NGX_ENGINE_TYPE_CUSTOM,
            "The Beatle Band 0.1", paths[0], device, &info));
        int available = 0;
        return initialized && NVSDK_NGX_SUCCEED(NVSDK_NGX_D3D12_GetCapabilityParameters(&capabilities)) &&
            NVSDK_NGX_SUCCEED(capabilities->Get(NVSDK_NGX_Parameter_SuperSampling_Available, &available)) &&
            available && NVSDK_NGX_SUCCEED(NVSDK_NGX_D3D12_AllocateParameters(&parameters));
    }
    bool dlss(ID3D12GraphicsCommandList *list, ID3D12Resource **input, const float *sample,
              float elapsed, bool reset) {
        if (!feature) {
            NVSDK_NGX_DLSS_Create_Params create{};
            create.Feature = {render_width, render_height, width, height, modes[profile]};
            create.InFeatureCreateFlags = NVSDK_NGX_DLSS_Feature_Flags_MVLowRes |
                NVSDK_NGX_DLSS_Feature_Flags_AutoExposure;
            auto result = NGX_D3D12_CREATE_DLSS_EXT(list, 1, 1, &feature, parameters, &create);
            if (NVSDK_NGX_FAILED(result)) {
                std::fprintf(stderr, "[motion] NGX creation failed 0x%x\n", unsigned(result));
                return false;
            }
        }
        NVSDK_NGX_D3D12_DLSS_Eval_Params eval{};
        eval.Feature.pInColor = input[0];
        eval.pInDepth = input[1];
        eval.pInMotionVectors = input[2];
        eval.Feature.pInOutput = input[3];
        eval.InRenderSubrectDimensions = {render_width, render_height};
        eval.InJitterOffsetX = sample[0];
        eval.InJitterOffsetY = sample[1];
        eval.InFrameTimeDeltaInMsec = elapsed;
        eval.InPreExposure = eval.InExposureScale = 1.f;
        eval.InMVScaleX = eval.InMVScaleY = 1.f;
        eval.InReset = reset;
        auto result = NGX_D3D12_EVALUATE_DLSS_EXT(list, feature, parameters, &eval);
        if (NVSDK_NGX_FAILED(result)) std::fprintf(stderr, "[motion] NGX evaluation failed 0x%x\n", unsigned(result));
        return NVSDK_NGX_SUCCEED(result);
    }
#endif
#ifdef BAND_FSR_DLL
    HMODULE library{};
    ffxContext context{};
    PfnFfxDestroyContext destroy{};
    PfnFfxDispatch dispatch{};
    PfnFfxQuery query{};
    PfnFfxCreateContext create{};
    uint64_t version_id{};

    bool open_fsr() {
        library = LoadLibraryExW(BAND_FSR_DLL, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR);
        if (!library) return false;
        query = reinterpret_cast<PfnFfxQuery>(GetProcAddress(library, "ffxQuery"));
        create = reinterpret_cast<PfnFfxCreateContext>(GetProcAddress(library, "ffxCreateContext"));
        destroy = reinterpret_cast<PfnFfxDestroyContext>(GetProcAddress(library, "ffxDestroyContext"));
        dispatch = reinterpret_cast<PfnFfxDispatch>(GetProcAddress(library, "ffxDispatch"));
        if (!query || !create || !dispatch || !destroy) return false;
        uint64_t count = 32, available[32]{};
        const char *names[32]{};
        ffxQueryDescGetVersions versions{{FFX_API_QUERY_DESC_TYPE_GET_VERSIONS},
            FFX_API_CREATE_CONTEXT_DESC_TYPE_UPSCALE, device, &count, available, names};
        if (query(nullptr, &versions.header) || count > 32) return false;
        for (unsigned i=0; i<count; ++i) {
            if (!names[i] || std::strcmp(names[i], "3.1.6")) continue;
            version_id = available[i];
            return true;
        }
        return false;
    }
    bool prepare_fsr() {
        if (context) return true;
        if (!create || !version_id) return false;
        ffxOverrideVersion pin{{FFX_API_DESC_TYPE_OVERRIDE_VERSION}, version_id};
        ffxCreateContextDescUpscaleVersion version{{FFX_API_CREATE_CONTEXT_DESC_TYPE_UPSCALE_VERSION,
            &pin.header}, FFX_UPSCALER_VERSION};
        ffxCreateBackendDX12Desc backend{{FFX_API_CREATE_CONTEXT_DESC_TYPE_BACKEND_DX12, &version.header}, device};
        ffxCreateContextDescUpscale desc{{FFX_API_CREATE_CONTEXT_DESC_TYPE_UPSCALE, &backend.header},
            FFX_UPSCALE_ENABLE_AUTO_EXPOSURE | FFX_UPSCALE_ENABLE_DYNAMIC_RESOLUTION, {width, height}, {width, height}, nullptr};
        return !create(&context, &desc.header, nullptr) && context;
    }
    bool fsr_extent(unsigned mode, unsigned *w, unsigned *h) {
        ffxQueryDescUpscaleGetRenderResolutionFromQualityMode request{
            {FFX_API_QUERY_DESC_TYPE_UPSCALE_GETRENDERRESOLUTIONFROMQUALITYMODE},
            width, height, mode, w, h};
        return query(&context, &request.header) == 0;
    }
    bool fsr(ID3D12GraphicsCommandList *list, ID3D12Resource **input, const float *sample,
             float elapsed, bool reset) {
        ffxDispatchDescUpscale params{};
        params.header.type = FFX_API_DISPATCH_DESC_TYPE_UPSCALE;
        params.commandList = list;
        const auto read = FFX_API_RESOURCE_STATE_COMPUTE_READ;
        params.color = ffxApiGetResourceDX12(input[0], read);
        params.depth = ffxApiGetResourceDX12(input[1], read);
        params.motionVectors = ffxApiGetResourceDX12(input[2], read);
        params.output = ffxApiGetResourceDX12(input[3], FFX_API_RESOURCE_STATE_UNORDERED_ACCESS);
        params.renderSize = {render_width, render_height};
        params.upscaleSize = {width, height};
        params.jitterOffset = {sample[0], sample[1]};
        params.motionVectorScale = {1.f, 1.f};
        params.frameTimeDelta = elapsed;
        params.preExposure = 1.f;
        params.cameraNear = 0.1f;
        params.cameraFar = 1000.f;
        params.cameraFovAngleVertical = 1.04719755f;
        params.viewSpaceToMetersFactor = 1.f;
        params.reset = reset;
        return dispatch(&context, &params.header) == 0;
    }
#endif
    ~BandReconstruction() {
#ifdef BAND_FSR_DLL
        if (context) destroy(&context, nullptr);
        if (library) FreeLibrary(library);
#endif
#ifdef BAND_DLSS_ROOT
        if (feature) NVSDK_NGX_D3D12_ReleaseFeature(feature);
        if (parameters) NVSDK_NGX_D3D12_DestroyParameters(parameters);
        if (capabilities) NVSDK_NGX_D3D12_DestroyParameters(capabilities);
        if (initialized) NVSDK_NGX_D3D12_Shutdown1(device);
#endif
    }
};

extern "C" BandReconstruction *band_open_reconstruction(ID3D12Device *device, unsigned width,
                                                        unsigned height, unsigned *support) {
    auto state = new(std::nothrow) BandReconstruction{device, width, height};
    if (!state) return nullptr;
#ifdef BAND_DLSS_ROOT
    if (state->open_dlss()) *support |= 1;
#endif
#ifdef BAND_FSR_DLL
    if (state->open_fsr()) *support |= 2;
#endif
    std::fprintf(stderr, "[motion] supported=%u native=%ux%u\n", *support, width, height);
    return state;
}

// A failed display transaction must keep the old provider and dimensions.
extern "C" bool band_prepare_reconstruction(BandReconstruction *state, unsigned provider,
    unsigned mode, unsigned *width, unsigned *height) {
    if (!state || mode > 3) return false;
    bool ok = false;
    *width = state->width;
    *height = state->height;
#ifdef BAND_DLSS_ROOT
    if (provider == 1) ok = mode == 0 || state->dlss_extent(mode, width, height);
#endif
#ifdef BAND_FSR_DLL
    if (provider == 2 && state->prepare_fsr())
        ok = mode == 0 || state->fsr_extent(mode, width, height);
#endif
    return ok && *width && *height && *width <= state->width && *height <= state->height &&
           (!mode || (*width < state->width && *height < state->height));
}

extern "C" void band_commit_profile(BandReconstruction *state, unsigned profile, unsigned w, unsigned h) {
#ifdef BAND_DLSS_ROOT
    if (state->feature && (state->profile != profile || state->render_width != w || state->render_height != h)) {
        NVSDK_NGX_D3D12_ReleaseFeature(state->feature);
        state->feature = nullptr;
    }
#endif
    state->profile = profile;
    state->render_width = w;
    state->render_height = h;
}

// The renderer calls this only after committing a change at the frame fence.
extern "C" void band_retire_reconstruction(BandReconstruction *state, unsigned active) {
    if (!state) return;
#ifdef BAND_FSR_DLL
    if (active != 2 && state->context) {
        state->destroy(&state->context, nullptr);
        state->context = nullptr;
    }
#endif
#ifdef BAND_DLSS_ROOT
    if (active != 1 && state->feature) {
        NVSDK_NGX_D3D12_ReleaseFeature(state->feature);
        state->feature = nullptr;
    }
#endif
}

extern "C" void band_close_reconstruction(BandReconstruction *state) { delete state; }

extern "C" bool band_dispatch_reconstruction(BandReconstruction *state, unsigned provider,
    ID3D12GraphicsCommandList *list, ID3D12Resource **input, const float *sample, float elapsed, bool reset) {
#ifdef BAND_DLSS_ROOT
    if (provider == 1) return state->dlss(list, input, sample, elapsed, reset);
#endif
#ifdef BAND_FSR_DLL
    if (provider == 2) return state->fsr(list, input, sample, elapsed, reset);
#endif
    return false;
}
