//! Generated from NVIDIA's NvApiDriverSettings.h (upstream nvidiaProfileInspector).
//!
//! The original repository keeps this data as a C header (`NvApiDriverSettings.h`,
//! consumed through a T4 template that emits C# enums). This program embeds
//! the identical tables as static data instead of carrying a C source file.
//!
//! The notice of that file:
//!
//! ```text
//! Copyright NVIDIA Corporation.  All rights reserved.
//!
//! NOTICE TO USER:
//!
//! This source code is subject to NVIDIA ownership rights under U.S.
//! and international Copyright laws.  Users and possessors of this
//! source code are hereby granted a nonexclusive, royalty-free
//! license to use this code in individual and commercial software.
//!
//! NVIDIA MAKES NO REPRESENTATION ABOUT THE SUITABILITY OF THIS SOURCE
//! CODE FOR ANY PURPOSE. IT IS PROVIDED "AS IS" WITHOUT EXPRESS OR
//! IMPLIED WARRANTY OF ANY KIND. NVIDIA DISCLAIMS ALL WARRANTIES WITH
//! REGARD TO THIS SOURCE CODE, INCLUDING ALL IMPLIED WARRANTIES OF
//! MERCHANTABILITY, NONINFRINGEMENT, AND FITNESS FOR A PARTICULAR
//! PURPOSE. IN NO EVENT SHALL NVIDIA BE LIABLE FOR ANY SPECIAL,
//! INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, OR ANY DAMAGES
//! WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN
//! AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING
//! OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOURCE
//! CODE.
//!
//! U.S. Government End Users. This source code is a "commercial item"
//! as that term is defined at 48 C.F.R. 2.101 (OCT 1995), consisting
//! of "commercial computer  software" and "commercial computer software
//! documentation" as such terms are used in 48 C.F.R. 12.212 (SEPT 1995)
//! and is provided to the U.S. Government only as a commercial end item.
//! Consistent with 48 C.F.R.12.212 and 48 C.F.R. 227.7202-1 through
//! 227.7202-4 (JUNE 1995), all U.S. Government End Users acquire the
//! source code with only those rights set forth herein.
//!
//! Any use of this source code in individual and commercial software must
//! include, in the user documentation and internal comments to the code,
//! the above Disclaimer and U.S. Government End Users Notice.
//! ```

/// One predefined constant value: `(full enum member text, numeric value)` exactly
/// as the C# `Enum.GetNames` based implementation sees them.
pub struct ConstantValue {
    pub symbol: &'static str,
    pub value: u32,
}

#[allow(dead_code)] // generated table: display_name mirrors <KEY>_STRING defines
pub struct ConstantSetting {
    /// Numeric ESetting id.
    pub id: u32,
    /// Full ESetting variant name including the trailing "_ID".
    pub esetting_name: &'static str,
    /// Human readable display name from the matching `<KEY>_STRING` define.
    pub display_name: Option<&'static str>,
    /// Mirrors `<base>_DEFAULT` when present.
    pub default_value: Option<u32>,
    pub values: &'static [ConstantValue],
}

pub const CONSTANT_SETTINGS: &[ConstantSetting] = &[
    ConstantSetting {
        id: 0x2089BF6C,
        esetting_name: "OGL_AA_LINE_GAMMA_ID",
        display_name: Some("Antialiasing - Line gamma"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_AA_LINE_GAMMA_DISABLED",
                value: 0x10,
            },
            ConstantValue {
                symbol: "OGL_AA_LINE_GAMMA_ENABLED",
                value: 0x23,
            },
            ConstantValue {
                symbol: "OGL_AA_LINE_GAMMA_MIN",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_AA_LINE_GAMMA_MAX",
                value: 0x64,
            },
        ],
    },
    ConstantSetting {
        id: 0x2072C5A3,
        esetting_name: "OGL_CPL_GDI_COMPATIBILITY_ID",
        display_name: Some("OpenGL GDI compatibility"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_CPL_GDI_COMPATIBILITY_PREFER_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_CPL_GDI_COMPATIBILITY_PREFER_ENABLED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_CPL_GDI_COMPATIBILITY_AUTO",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x20D690F8,
        esetting_name: "OGL_CPL_PREFER_DXPRESENT_ID",
        display_name: Some("Vulkan/OpenGL present method"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_CPL_PREFER_DXPRESENT_PREFER_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_CPL_PREFER_DXPRESENT_PREFER_ENABLED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_CPL_PREFER_DXPRESENT_AUTO",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x2097C2F6,
        esetting_name: "OGL_DEEP_COLOR_SCANOUT_ID",
        display_name: Some("Deep color for 3D applications"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_DEEP_COLOR_SCANOUT_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_DEEP_COLOR_SCANOUT_ENABLE",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x206A6582,
        esetting_name: "OGL_DEFAULT_SWAP_INTERVAL_ID",
        display_name: Some("OpenGL default swap interval"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_TEAR",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_VSYNC_ONE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_VSYNC",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_VALUE_MASK",
                value: 0xFFFF,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_FORCE_MASK",
                value: 0xF0000000,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_FORCE_OFF",
                value: 0xF0000000,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_FORCE_ON",
                value: 0x10000000,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_APP_CONTROLLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_DISABLE",
                value: 0xFFFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x206C4581,
        esetting_name: "OGL_DEFAULT_SWAP_INTERVAL_FRACTIONAL_ID",
        display_name: Some("OpenGL default swap interval fraction"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_FRACTIONAL_ZERO_SCANLINES",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_FRACTIONAL_ONE_FULL_FRAME_OF_SCANLINES",
                value: 0x64,
            },
        ],
    },
    ConstantSetting {
        id: 0x20655CFA,
        esetting_name: "OGL_DEFAULT_SWAP_INTERVAL_SIGN_ID",
        display_name: Some("OpenGL default swap interval sign"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_SIGN_POSITIVE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_DEFAULT_SWAP_INTERVAL_SIGN_NEGATIVE",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x209DF23E,
        esetting_name: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_ID",
        display_name: Some("Event Log Severity Threshold"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_CRITICAL",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_WARNING",
                value: 0x2,
            },
            ConstantValue {
                symbol: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_INFORMATION",
                value: 0x3,
            },
            ConstantValue {
                symbol: "OGL_EVENT_LOG_SEVERITY_THRESHOLD_ALL",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x20FF7493,
        esetting_name: "OGL_EXTENSION_STRING_VERSION_ID",
        display_name: Some("Extension String version"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x201F619F,
        esetting_name: "OGL_FORCE_BLIT_ID",
        display_name: Some("Buffer-flipping mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_FORCE_BLIT_ON",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_FORCE_BLIT_OFF",
                value: 0x0,
            },
        ],
    },
    ConstantSetting {
        id: 0x204D9A0C,
        esetting_name: "OGL_FORCE_STEREO_ID",
        display_name: Some("Force Stereo shuttering"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_FORCE_STEREO_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_FORCE_STEREO_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x20D0F3E6,
        esetting_name: "OGL_IMPLICIT_GPU_AFFINITY_ID",
        display_name: Some("Preferred OpenGL GPU"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x208E55E3,
        esetting_name: "OGL_MAX_FRAMES_ALLOWED_ID",
        display_name: Some("Maximum frames allowed"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x209AE66F,
        esetting_name: "OGL_OVERLAY_PIXEL_TYPE_ID",
        display_name: Some("Exported Overlay pixel types"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_OVERLAY_PIXEL_TYPE_NONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_OVERLAY_PIXEL_TYPE_CI",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_OVERLAY_PIXEL_TYPE_RGBA",
                value: 0x2,
            },
            ConstantValue {
                symbol: "OGL_OVERLAY_PIXEL_TYPE_CI_AND_RGBA",
                value: 0x3,
            },
        ],
    },
    ConstantSetting {
        id: 0x206C28C4,
        esetting_name: "OGL_OVERLAY_SUPPORT_ID",
        display_name: Some("Enable overlay"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_OVERLAY_SUPPORT_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_OVERLAY_SUPPORT_ON",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_OVERLAY_SUPPORT_FORCE_SW",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x20797D6C,
        esetting_name: "OGL_QUALITY_ENHANCEMENTS_ID",
        display_name: Some("High level control of the rendering quality on OpenGL"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_QUALITY_ENHANCEMENTS_HQUAL",
                value: 0xFFFFFFF6,
            },
            ConstantValue {
                symbol: "OGL_QUALITY_ENHANCEMENTS_QUAL",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_QUALITY_ENHANCEMENTS_PERF",
                value: 0xA,
            },
            ConstantValue {
                symbol: "OGL_QUALITY_ENHANCEMENTS_HPERF",
                value: 0x14,
            },
        ],
    },
    ConstantSetting {
        id: 0x20A29055,
        esetting_name: "OGL_SINGLE_BACKDEPTH_BUFFER_ID",
        display_name: Some("Unified back/depth buffer"),
        default_value: Some(0xFFFFFFFF),
        values: &[
            ConstantValue {
                symbol: "OGL_SINGLE_BACKDEPTH_BUFFER_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_SINGLE_BACKDEPTH_BUFFER_ENABLE",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x2092D3BE,
        esetting_name: "OGL_SLI_MULTICAST_ID",
        display_name: Some("Enable NV_gpu_multicast extension"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_SLI_MULTICAST_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_SLI_MULTICAST_ENABLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_SLI_MULTICAST_FORCE_DISABLE",
                value: 0x2,
            },
            ConstantValue {
                symbol: "OGL_SLI_MULTICAST_ALLOW_MOSAIC",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x20C1221E,
        esetting_name: "OGL_THREAD_CONTROL_ID",
        display_name: Some("Threaded optimization"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_THREAD_CONTROL_ENABLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_THREAD_CONTROL_DISABLE",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x202888C1,
        esetting_name: "OGL_TMON_LEVEL_ID",
        display_name: Some("Event Log Tmon Severity Threshold"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_CRITICAL",
                value: 0x1,
            },
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_WARNING",
                value: 0x2,
            },
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_INFORMATION",
                value: 0x3,
            },
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_MOST",
                value: 0x4,
            },
            ConstantValue {
                symbol: "OGL_TMON_LEVEL_VERBOSE",
                value: 0x5,
            },
        ],
    },
    ConstantSetting {
        id: 0x20FDD1F9,
        esetting_name: "OGL_TRIPLE_BUFFER_ID",
        display_name: Some("Triple buffering"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "OGL_TRIPLE_BUFFER_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OGL_TRIPLE_BUFFER_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10ECDB82,
        esetting_name: "AA_BEHAVIOR_FLAGS_ID",
        display_name: Some("Antialiasing - Behavior Flags"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_NONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_TREAT_OVERRIDE_AS_APP_CONTROLLED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_TREAT_OVERRIDE_AS_ENHANCE",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_DISABLE_OVERRIDE",
                value: 0x3,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_TREAT_ENHANCE_AS_APP_CONTROLLED",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_TREAT_ENHANCE_AS_OVERRIDE",
                value: 0x8,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_DISABLE_ENHANCE",
                value: 0xC,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_MAP_VCAA_TO_MULTISAMPLING",
                value: 0x10000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_SLI_DISABLE_TRANSPARENCY_SUPERSAMPLING",
                value: 0x20000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_DISABLE_CPLAA",
                value: 0x40000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_SKIP_RT_DIM_CHECK_FOR_ENHANCE",
                value: 0x80000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_DISABLE_SLIAA",
                value: 0x100000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_AA_RT_BPP_DIV_4",
                value: 0xF0000000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_AA_RT_BPP_DIV_4_SHIFT",
                value: 0x1C,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_NON_AA_RT_BPP_DIV_4",
                value: 0xF000000,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_NON_AA_RT_BPP_DIV_4_SHIFT",
                value: 0x18,
            },
            ConstantValue {
                symbol: "AA_BEHAVIOR_FLAGS_MASK",
                value: 0xFF1F000F,
            },
        ],
    },
    ConstantSetting {
        id: 0x10FC2D9C,
        esetting_name: "AA_MODE_ALPHATOCOVERAGE_ID",
        display_name: Some("Antialiasing - Transparency Multisampling"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "AA_MODE_ALPHATOCOVERAGE_MODE_MASK",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_MODE_ALPHATOCOVERAGE_MODE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_ALPHATOCOVERAGE_MODE_ON",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_MODE_ALPHATOCOVERAGE_MODE_MAX",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x107D639D,
        esetting_name: "AA_MODE_GAMMACORRECTION_ID",
        display_name: Some("Antialiasing - Gamma correction"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_MASK",
                value: 0x3,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_ON_IF_FOS",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_ON_ALWAYS",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_MAX",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_DEFAULT_TESLA",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_GAMMACORRECTION_DEFAULT_FERMI",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x10D773D2,
        esetting_name: "AA_MODE_METHOD_ID",
        display_name: Some("Antialiasing - Setting"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AA_MODE_METHOD_NONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_2X_H",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_2X_V",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_1_5X1_5",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x03",
                value: 0x3,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x04",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_4X",
                value: 0x5,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_4X_BIAS",
                value: 0x6,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_4X_GAUSSIAN",
                value: 0x7,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x08",
                value: 0x8,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x09",
                value: 0x9,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_9X",
                value: 0xA,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_9X_BIAS",
                value: 0xB,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_16X",
                value: 0xC,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_16X_BIAS",
                value: 0xD,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_2X_DIAGONAL",
                value: 0xE,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_2X_QUINCUNX",
                value: 0xF,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_4X",
                value: 0x10,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x11",
                value: 0x11,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_4X_GAUSSIAN",
                value: 0x12,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_4X_SKEWED_4TAP",
                value: 0x13,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x14",
                value: 0x14,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_FREE_0x15",
                value: 0x15,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_6X",
                value: 0x16,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_6X_SKEWED_6TAP",
                value: 0x17,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_8X",
                value: 0x18,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_8X_SKEWED_8TAP",
                value: 0x19,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_16X",
                value: 0x1A,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_4X_GAMMA",
                value: 0x1B,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_16X",
                value: 0x1C,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_VCAA_32X_8v24",
                value: 0x1D,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_CORRUPTION_CHECK",
                value: 0x1E,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_6X_CT",
                value: 0x1F,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_2X_DIAGONAL_GAMMA",
                value: 0x20,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_4X_GAMMA",
                value: 0x21,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_4X_FOSGAMMA",
                value: 0x22,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_2X_DIAGONAL_FOSGAMMA",
                value: 0x23,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERSAMPLE_4X_FOSGAMMA",
                value: 0x24,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MULTISAMPLE_8X",
                value: 0x25,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_VCAA_8X_4v4",
                value: 0x26,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_VCAA_16X_4v12",
                value: 0x27,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_VCAA_16X_8v8",
                value: 0x28,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_32X",
                value: 0x29,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERVCAA_64X_4v12",
                value: 0x2A,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_SUPERVCAA_64X_8v8",
                value: 0x2B,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_64X",
                value: 0x2C,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_MIXEDSAMPLE_128X",
                value: 0x2D,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_COUNT",
                value: 0x2E,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_METHOD_MASK",
                value: 0xFFFF,
            },
            ConstantValue {
                symbol: "AA_MODE_METHOD_METHOD_MAX",
                value: 0xF1C57815,
            },
        ],
    },
    ConstantSetting {
        id: 0x10D48A85,
        esetting_name: "AA_MODE_REPLAY_ID",
        display_name: Some("Antialiasing - Transparency Supersampling"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_MASK",
                value: 0x70,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_ONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_TWO",
                value: 0x10,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_FOUR",
                value: 0x20,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_EIGHT",
                value: 0x30,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_SAMPLES_MAX",
                value: 0x30,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_MASK",
                value: 0xF,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_ALPHA_TEST",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_PIXEL_KILL",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_DYN_BRANCH",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_OPTIMAL",
                value: 0x4,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_ALL",
                value: 0x8,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MODE_MAX",
                value: 0xF,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_TRANSPARENCY",
                value: 0x23,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_DISALLOW_TRAA",
                value: 0x100,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_TRANSPARENCY_DEFAULT_TESLA",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_TRANSPARENCY_DEFAULT_FERMI",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_REPLAY_MASK",
                value: 0x17F,
            },
        ],
    },
    ConstantSetting {
        id: 0x107EFC5B,
        esetting_name: "AA_MODE_SELECTOR_ID",
        display_name: Some("Antialiasing - Mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_MASK",
                value: 0x3,
            },
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_APP_CONTROL",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_OVERRIDE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_ENHANCE",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_MAX",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x107AFC5B,
        esetting_name: "AA_MODE_SELECTOR_SLIAA_ID",
        display_name: Some("Antialiasing - SLI AA"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_SLIAA_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AA_MODE_SELECTOR_SLIAA_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x101E61A9,
        esetting_name: "ANISO_MODE_LEVEL_ID",
        display_name: Some("Anisotropic filtering setting"),
        default_value: Some(0x1),
        values: &[
            ConstantValue {
                symbol: "ANISO_MODE_LEVEL_MASK",
                value: 0xFFFF,
            },
            ConstantValue {
                symbol: "ANISO_MODE_LEVEL_NONE_POINT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "ANISO_MODE_LEVEL_NONE_LINEAR",
                value: 0x1,
            },
            ConstantValue {
                symbol: "ANISO_MODE_LEVEL_MAX",
                value: 0x10,
            },
        ],
    },
    ConstantSetting {
        id: 0x10D2BB16,
        esetting_name: "ANISO_MODE_SELECTOR_ID",
        display_name: Some("Anisotropic filtering mode"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "ANISO_MODE_SELECTOR_MASK",
                value: 0xF,
            },
            ConstantValue {
                symbol: "ANISO_MODE_SELECTOR_APP",
                value: 0x0,
            },
            ConstantValue {
                symbol: "ANISO_MODE_SELECTOR_USER",
                value: 0x1,
            },
            ConstantValue {
                symbol: "ANISO_MODE_SELECTOR_COND",
                value: 0x2,
            },
            ConstantValue {
                symbol: "ANISO_MODE_SELECTOR_MAX",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x1035DB89,
        esetting_name: "ANSEL_ALLOW_ID",
        display_name: Some("NVIDIA Predefined Ansel Usage"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "ANSEL_ALLOW_DISALLOWED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "ANSEL_ALLOW_ALLOWED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1085DA8A,
        esetting_name: "ANSEL_ALLOWLISTED_ID",
        display_name: Some("Ansel flags for enabled applications"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "ANSEL_ALLOWLISTED_DISALLOWED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "ANSEL_ALLOWLISTED_ALLOWED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1075D972,
        esetting_name: "ANSEL_ENABLE_ID",
        display_name: Some("Enable Ansel"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "ANSEL_ENABLE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "ANSEL_ENABLE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10835016,
        esetting_name: "APPIDLE_DYNAMIC_FRL_FPS_ID",
        display_name: Some("Idle Application Max FPS Limit"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10835017,
        esetting_name: "APPIDLE_DYNAMIC_FRL_THRESHOLD_TIME_ID",
        display_name: Some("Idle Application Threshold Time out in seconds"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x104554B6,
        esetting_name: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_ID",
        display_name: Some("Application Profile Notification Popup Timeout"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_NINE_SECONDS",
                value: 0x9,
            },
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_FIFTEEN_SECONDS",
                value: 0xF,
            },
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_THIRTY_SECONDS",
                value: 0x1E,
            },
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_ONE_MINUTE",
                value: 0x3C,
            },
            ConstantValue {
                symbol: "APPLICATION_PROFILE_NOTIFICATION_TIMEOUT_TWO_MINUTES",
                value: 0x78,
            },
        ],
    },
    ConstantSetting {
        id: 0x107CDDBC,
        esetting_name: "APPLICATION_STEAM_ID_ID",
        display_name: Some("Steam Application ID"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10115C8C,
        esetting_name: "BATTERY_BOOST_APP_FPS_ID",
        display_name: Some("Battery Boost Application FPS"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "BATTERY_BOOST_APP_FPS_MIN",
                value: 0x1,
            },
            ConstantValue {
                symbol: "BATTERY_BOOST_APP_FPS_MAX",
                value: 0x3FF,
            },
            ConstantValue {
                symbol: "BATTERY_BOOST_APP_FPS_NO_OVERRIDE",
                value: 0x0,
            },
        ],
    },
    ConstantSetting {
        id: 0x106D5CFF,
        esetting_name: "CPL_HIDDEN_PROFILE_ID",
        display_name: Some("Do not display this profile in the Control Panel"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "CPL_HIDDEN_PROFILE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "CPL_HIDDEN_PROFILE_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10354FF8,
        esetting_name: "CUDA_EXCLUDED_GPUS_ID",
        display_name: Some("List of Universal GPU ids"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10D1EF29,
        esetting_name: "D3DOGL_GPU_MAX_POWER_ID",
        display_name: Some("Maximum GPU Power"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x108F0841,
        esetting_name: "EXPORT_PERF_COUNTERS_ID",
        display_name: Some("Export Performance Counters"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "EXPORT_PERF_COUNTERS_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "EXPORT_PERF_COUNTERS_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10115C8D,
        esetting_name: "EXTERNAL_QUIET_MODE_ID",
        display_name: Some("External Quiet Mode (XQM)"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "EXTERNAL_QUIET_MODE_ON",
                value: 0x1,
            },
            ConstantValue {
                symbol: "EXTERNAL_QUIET_MODE_OFF",
                value: 0x0,
            },
        ],
    },
    ConstantSetting {
        id: 0x10835002,
        esetting_name: "FRL_FPS_ID",
        display_name: Some("Frame Rate Limiter"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "FRL_FPS_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "FRL_FPS_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "FRL_FPS_MAX",
                value: 0x3FF,
            },
        ],
    },
    ConstantSetting {
        id: 0x1034CB89,
        esetting_name: "FXAA_ALLOW_ID",
        display_name: Some("NVIDIA Predefined FXAA Usage"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "FXAA_ALLOW_DISALLOWED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "FXAA_ALLOW_ALLOWED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1074C972,
        esetting_name: "FXAA_ENABLE_ID",
        display_name: Some("Enable FXAA"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "FXAA_ENABLE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "FXAA_ENABLE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1068FB9C,
        esetting_name: "FXAA_INDICATOR_ENABLE_ID",
        display_name: Some("Enable FXAA Indicator"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "FXAA_INDICATOR_ENABLE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "FXAA_INDICATOR_ENABLE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1095F170,
        esetting_name: "LATENCY_INDICATOR_AUTOALIGN_ID",
        display_name: Some("Autoalign flash indicator"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "LATENCY_INDICATOR_AUTOALIGN_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "LATENCY_INDICATOR_AUTOALIGN_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10287051,
        esetting_name: "MCSFRSHOWSPLIT_ID",
        display_name: Some("SLI indicator"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "MCSFRSHOWSPLIT_DISABLED",
                value: 0x34534064,
            },
            ConstantValue {
                symbol: "MCSFRSHOWSPLIT_ENABLED",
                value: 0x24545582,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41DF4,
        esetting_name: "NGX_DLAA_OVERRIDE_ID",
        display_name: Some("Override DLSS mode to be DLAA"),
        default_value: Some(0x0),
        values: &[ConstantValue {
            symbol: "NGX_DLAA_OVERRIDE_DLAA_ON",
            value: 0x1,
        }],
    },
    ConstantSetting {
        id: 0x10562D0F,
        esetting_name: "NGX_DLSSG_DYNAMIC_MULTI_FRAME_COUNT_MAX_ID",
        display_name: Some("Override maximum DLSSG dynamic multi frame count"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_MULTI_FRAME_COUNT_MAX_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_MULTI_FRAME_COUNT_MAX_MIN",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_MULTI_FRAME_COUNT_MAX_MAX",
                value: 0xFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10CF4125,
        esetting_name: "NGX_DLSSG_DYNAMIC_TARGET_FRAME_RATE_ID",
        display_name: Some("Override DLSSG Target Frame Rate"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_TARGET_FRAME_RATE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_TARGET_FRAME_RATE_MIN",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_TARGET_FRAME_RATE_MAX",
                value: 0xFFFFFF,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_DYNAMIC_TARGET_FRAME_RATE_AUTO",
                value: 0x1000000,
            },
        ],
    },
    ConstantSetting {
        id: 0x10308298,
        esetting_name: "NGX_DLSSG_MODE_ID",
        display_name: Some("Override DLSSG mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSSG_MODE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MODE_OFF",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MODE_ON",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MODE_AUTO",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MODE_DYNAMIC",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x104D6667,
        esetting_name: "NGX_DLSSG_MULTI_FRAME_COUNT_ID",
        display_name: Some("Override DLSSG multi-frame count"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSSG_MULTI_FRAME_COUNT_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MULTI_FRAME_COUNT_MIN",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSSG_MULTI_FRAME_COUNT_MAX",
                value: 0xF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41E03,
        esetting_name: "NGX_DLSS_FG_OVERRIDE_ID",
        display_name: Some("Enable DLSS-FG override"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41DF1,
        esetting_name: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_ID",
        display_name: Some("Override DLSS-FG preset"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_A",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_B",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_C",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_D",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_E",
                value: 0x5,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_F",
                value: 0x6,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_G",
                value: 0x7,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_H",
                value: 0x8,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_I",
                value: 0x9,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_J",
                value: 0xA,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_K",
                value: 0xB,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_L",
                value: 0xC,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_M",
                value: 0xD,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_N",
                value: 0xE,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_O",
                value: 0xF,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_P",
                value: 0x10,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Q",
                value: 0x11,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_R",
                value: 0x12,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_S",
                value: 0x13,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_T",
                value: 0x14,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_U",
                value: 0x15,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_V",
                value: 0x16,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_W",
                value: 0x17,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_X",
                value: 0x18,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Y",
                value: 0x19,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Z",
                value: 0x1A,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Default",
                value: 0xFFFFFE,
            },
            ConstantValue {
                symbol: "NGX_DLSS_FG_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Latest",
                value: 0xFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10C7D57E,
        esetting_name: "NGX_DLSS_FG_OVERRIDE_RESERVED_KEY1_ID",
        display_name: Some("Override reserved key 1 for FG"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10C7D519,
        esetting_name: "NGX_DLSS_FG_OVERRIDE_RESERVED_KEY2_ID",
        display_name: Some("Override reserved key 2 for FG"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10E41E04,
        esetting_name: "NGX_DLSS_NR_OVERRIDE_ID",
        display_name: Some("Enable DLSS NR override"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41DF8,
        esetting_name: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_ID",
        display_name: Some("Override DLSS NR presets"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_A",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_B",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_C",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_D",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Latest",
                value: 0xFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41E05,
        esetting_name: "NGX_DLSS_NR_SL_OVERRIDE_ID",
        display_name: Some("Enable DLSS NR SL override"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_NR_SL_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_NR_SL_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10AFB76C,
        esetting_name: "NGX_DLSS_OVERRIDE_OPTIMAL_SETTINGS_ID",
        display_name: Some("Override DLSS performance mode to be ultra-perfomance"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_OVERRIDE_OPTIMAL_SETTINGS_NGX_DLSS_OVERRIDE_OPTIMAL_SETTINGS_NONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_OVERRIDE_OPTIMAL_SETTINGS_NGX_DLSS_OVERRIDE_OPTIMAL_SETTINGS_PERF_TO_9X",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10BD9423,
        esetting_name: "NGX_DLSS_RR_MODE_ID",
        display_name: Some("Override DLSS-RR performance mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_PERFORMANCE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_BALANCED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_QUALITY",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_SNIPPET_CONTROLLED",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_DLAA",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_ULTRA_PERFORMANCE",
                value: 0x5,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_MODE_NGX_DLSS_RR_MODE_CUSTOM",
                value: 0x6,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41E02,
        esetting_name: "NGX_DLSS_RR_OVERRIDE_ID",
        display_name: Some("Enable DLSS-RR override"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41DF7,
        esetting_name: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_ID",
        display_name: Some("Override DLSS-RR preset"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_A",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_B",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_C",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_D",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_E",
                value: 0x5,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_F",
                value: 0x6,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_G",
                value: 0x7,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_H",
                value: 0x8,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_I",
                value: 0x9,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_J",
                value: 0xA,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_K",
                value: 0xB,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_L",
                value: 0xC,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_M",
                value: 0xD,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_N",
                value: 0xE,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_O",
                value: 0xF,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Latest",
                value: 0xFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10C7D86C,
        esetting_name: "NGX_DLSS_RR_OVERRIDE_RESERVED_KEY1_ID",
        display_name: Some("Override reserved key 1 for RR"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10C7D597,
        esetting_name: "NGX_DLSS_RR_OVERRIDE_RESERVED_KEY2_ID",
        display_name: Some("Override reserved key 2 for RR"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10C7D4A2,
        esetting_name: "NGX_DLSS_RR_OVERRIDE_SCALING_RATIO_ID",
        display_name: Some("Override scaling ratio for DLSS-RR"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_SCALING_RATIO_MIN",
                value: 0x21,
            },
            ConstantValue {
                symbol: "NGX_DLSS_RR_OVERRIDE_SCALING_RATIO_MAX",
                value: 0x64,
            },
        ],
    },
    ConstantSetting {
        id: 0x10AFB768,
        esetting_name: "NGX_DLSS_SR_MODE_ID",
        display_name: Some("Override DLSS-SR performance mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_PERFORMANCE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_BALANCED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_QUALITY",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_SNIPPET_CONTROLLED",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_DLAA",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_ULTRA_PERFORMANCE",
                value: 0x5,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_CUSTOM",
                value: 0x6,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_MODE_NGX_DLSS_SR_MODE_RESERVED_A",
                value: 0x7,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41E01,
        esetting_name: "NGX_DLSS_SR_OVERRIDE_ID",
        display_name: Some("Enable DLSS-SR override"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10E41DF3,
        esetting_name: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_ID",
        display_name: Some("Override DLSS-SR presets"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_A",
                value: 0x1,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_B",
                value: 0x2,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_C",
                value: 0x3,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_D",
                value: 0x4,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_E",
                value: 0x5,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_F",
                value: 0x6,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_G",
                value: 0x7,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_H",
                value: 0x8,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_I",
                value: 0x9,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_J",
                value: 0xA,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_K",
                value: 0xB,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_L",
                value: 0xC,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_M",
                value: 0xD,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_N",
                value: 0xE,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_O",
                value: 0xF,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION_RENDER_PRESET_Latest",
                value: 0xFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x10C7D684,
        esetting_name: "NGX_DLSS_SR_OVERRIDE_RESERVED_KEY1_ID",
        display_name: Some("Override reserved key 1 for SR"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10C7D82C,
        esetting_name: "NGX_DLSS_SR_OVERRIDE_RESERVED_KEY2_ID",
        display_name: Some("Override reserved key 2 for SR"),
        default_value: Some(0x0),
        values: &[],
    },
    ConstantSetting {
        id: 0x10E41DF5,
        esetting_name: "NGX_DLSS_SR_OVERRIDE_SCALING_RATIO_ID",
        display_name: Some("Override scaling ratio for DLSS-SR"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_SCALING_RATIO_MIN",
                value: 0x21,
            },
            ConstantValue {
                symbol: "NGX_DLSS_SR_OVERRIDE_SCALING_RATIO_MAX",
                value: 0x64,
            },
        ],
    },
    ConstantSetting {
        id: 0x10444444,
        esetting_name: "NV_QUALITY_UPSCALING_ID",
        display_name: Some("NVIDIA Quality upscaling"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "NV_QUALITY_UPSCALING_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "NV_QUALITY_UPSCALING_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10F9DC83,
        esetting_name: "OPTIMUS_MAXAA_ID",
        display_name: Some("Maximum AA samples allowed for a given application"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "OPTIMUS_MAXAA_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "OPTIMUS_MAXAA_MAX",
                value: 0x10,
            },
        ],
    },
    ConstantSetting {
        id: 0x1094F16F,
        esetting_name: "PHYSXINDICATOR_ID",
        display_name: Some("Display the PhysX indicator"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PHYSXINDICATOR_DISABLED",
                value: 0x34534064,
            },
            ConstantValue {
                symbol: "PHYSXINDICATOR_ENABLED",
                value: 0x24545582,
            },
        ],
    },
    ConstantSetting {
        id: 0x1057EB71,
        esetting_name: "PREFERRED_PSTATE_ID",
        display_name: Some("Power management mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PREFERRED_PSTATE_ADAPTIVE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_PREFER_MAX",
                value: 0x1,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_DRIVER_CONTROLLED",
                value: 0x2,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_PREFER_CONSISTENT_PERFORMANCE",
                value: 0x3,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_PREFER_MIN",
                value: 0x4,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_OPTIMAL_POWER",
                value: 0x5,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PREFERRED_PSTATE_MAX",
                value: 0x5,
            },
        ],
    },
    ConstantSetting {
        id: 0x103BCCB5,
        esetting_name: "PREVENT_UI_AF_OVERRIDE_ID",
        display_name: Some("No override of Anisotropic filtering"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PREVENT_UI_AF_OVERRIDE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PREVENT_UI_AF_OVERRIDE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10F9DC82,
        esetting_name: "SHIM_MAXRES_ID",
        display_name: Some("Maximum resolution allowed for a given application"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10F9DC80,
        esetting_name: "SHIM_MCCOMPAT_ID",
        display_name: Some("Optimus flags for enabled applications"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10F9DC81,
        esetting_name: "SHIM_RENDERING_MODE_ID",
        display_name: Some("Enable application for Optimus"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x10F9DC84,
        esetting_name: "SHIM_RENDERING_OPTIONS_ID",
        display_name: Some("Shim Rendering Mode Options per application for Optimus"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x1033DCD1,
        esetting_name: "SLI_GPU_COUNT_ID",
        display_name: Some("Number of GPUs to use on SLI rendering mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_GPU_COUNT_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_GPU_COUNT_ONE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_GPU_COUNT_TWO",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_GPU_COUNT_THREE",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_GPU_COUNT_FOUR",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x1033DCD2,
        esetting_name: "SLI_PREDEFINED_GPU_COUNT_ID",
        display_name: Some("NVIDIA predefined number of GPUs to use on SLI rendering mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_ONE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_TWO",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_THREE",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_FOUR",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x1033DCD3,
        esetting_name: "SLI_PREDEFINED_GPU_COUNT_DX10_ID",
        display_name: Some(
            "NVIDIA predefined number of GPUs to use on SLI rendering mode on DirectX 10",
        ),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_DX10_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_DX10_ONE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_DX10_TWO",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_DX10_THREE",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_GPU_COUNT_DX10_FOUR",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x1033CEC1,
        esetting_name: "SLI_PREDEFINED_MODE_ID",
        display_name: Some("NVIDIA predefined SLI mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_FORCE_SINGLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_FORCE_AFR",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_FORCE_AFR2",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_FORCE_SFR",
                value: 0x4,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_FORCE_AFR_OF_SFR__FALLBACK_3AFR",
                value: 0x5,
            },
        ],
    },
    ConstantSetting {
        id: 0x1033CEC2,
        esetting_name: "SLI_PREDEFINED_MODE_DX10_ID",
        display_name: Some("NVIDIA predefined SLI mode on DirectX 10"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_FORCE_SINGLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_FORCE_AFR",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_FORCE_AFR2",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_FORCE_SFR",
                value: 0x4,
            },
            ConstantValue {
                symbol: "SLI_PREDEFINED_MODE_DX10_FORCE_AFR_OF_SFR__FALLBACK_3AFR",
                value: 0x5,
            },
        ],
    },
    ConstantSetting {
        id: 0x1033CED1,
        esetting_name: "SLI_RENDERING_MODE_ID",
        display_name: Some("SLI rendering mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_AUTOSELECT",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_FORCE_SINGLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_FORCE_AFR",
                value: 0x2,
            },
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_FORCE_AFR2",
                value: 0x3,
            },
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_FORCE_SFR",
                value: 0x4,
            },
            ConstantValue {
                symbol: "SLI_RENDERING_MODE_FORCE_AFR_OF_SFR__FALLBACK_3AFR",
                value: 0x5,
            },
        ],
    },
    ConstantSetting {
        id: 0x10111133,
        esetting_name: "VRPRERENDERLIMIT_ID",
        display_name: Some("Virtual Reality pre-rendered frames"),
        default_value: Some(0x1),
        values: &[
            ConstantValue {
                symbol: "VRPRERENDERLIMIT_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRPRERENDERLIMIT_MAX",
                value: 0xFF,
            },
            ConstantValue {
                symbol: "VRPRERENDERLIMIT_APP_CONTROLLED",
                value: 0x0,
            },
        ],
    },
    ConstantSetting {
        id: 0x1094F157,
        esetting_name: "VRRFEATUREINDICATOR_ID",
        display_name: Some("Toggle the VRR global feature"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRRFEATUREINDICATOR_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRRFEATUREINDICATOR_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1095F16F,
        esetting_name: "VRROVERLAYINDICATOR_ID",
        display_name: Some("Display the VRR Overlay Indicator"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRROVERLAYINDICATOR_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRROVERLAYINDICATOR_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x1094F1F7,
        esetting_name: "VRRREQUESTSTATE_ID",
        display_name: Some("VRR requested state"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRRREQUESTSTATE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRRREQUESTSTATE_FULLSCREEN_ONLY",
                value: 0x1,
            },
            ConstantValue {
                symbol: "VRRREQUESTSTATE_FULLSCREEN_AND_WINDOWED",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x10A879CF,
        esetting_name: "VRR_APP_OVERRIDE_ID",
        display_name: Some("G-SYNC"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_ALLOW",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_FORCE_OFF",
                value: 0x1,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_DISALLOW",
                value: 0x2,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_ULMB",
                value: 0x3,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_FIXED_REFRESH",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x10A879AC,
        esetting_name: "VRR_APP_OVERRIDE_REQUEST_STATE_ID",
        display_name: Some("G-SYNC"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_REQUEST_STATE_ALLOW",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_REQUEST_STATE_FORCE_OFF",
                value: 0x1,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_REQUEST_STATE_DISALLOW",
                value: 0x2,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_REQUEST_STATE_ULMB",
                value: 0x3,
            },
            ConstantValue {
                symbol: "VRR_APP_OVERRIDE_REQUEST_STATE_FIXED_REFRESH",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x1194F158,
        esetting_name: "VRR_MODE_ID",
        display_name: Some("Enable G-SYNC globally"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VRR_MODE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VRR_MODE_FULLSCREEN_ONLY",
                value: 0x1,
            },
            ConstantValue {
                symbol: "VRR_MODE_FULLSCREEN_AND_WINDOWED",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x101AE763,
        esetting_name: "VSYNCSMOOTHAFR_ID",
        display_name: Some("Flag to control smooth AFR behavior"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VSYNCSMOOTHAFR_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VSYNCSMOOTHAFR_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x10A879CE,
        esetting_name: "VSYNCVRRCONTROL_ID",
        display_name: Some("Variable refresh Rate"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VSYNCVRRCONTROL_DISABLE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VSYNCVRRCONTROL_ENABLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "VSYNCVRRCONTROL_NOTSUPPORTED",
                value: 0x9F95128E,
            },
        ],
    },
    ConstantSetting {
        id: 0x10FDEC23,
        esetting_name: "VSYNC_BEHAVIOR_FLAGS_ID",
        display_name: Some("Vsync - Behavior Flags"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "VSYNC_BEHAVIOR_FLAGS_NONE",
                value: 0x0,
            },
            ConstantValue {
                symbol: "VSYNC_BEHAVIOR_FLAGS_IGNORE_FLIPINTERVAL_MULTIPLE",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x11AE435C,
        esetting_name: "WKS_API_STEREO_EYES_EXCHANGE_ID",
        display_name: Some("Stereo - Swap eyes"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "WKS_API_STEREO_EYES_EXCHANGE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_EYES_EXCHANGE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x11E91A61,
        esetting_name: "WKS_API_STEREO_MODE_ID",
        display_name: Some("Stereo - Display mode"),
        default_value: Some(0xFFFFFFFF),
        values: &[
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_SHUTTER_GLASSES",
                value: 0x0,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_VERTICAL_INTERLACED",
                value: 0x1,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_TWINVIEW",
                value: 0x2,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_NV17_SHUTTER_GLASSES_AUTO",
                value: 0x3,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_NV17_SHUTTER_GLASSES_DAC0",
                value: 0x4,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_NV17_SHUTTER_GLASSES_DAC1",
                value: 0x5,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_COLOR_LINE",
                value: 0x6,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_COLOR_INTERLEAVED",
                value: 0x7,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_ANAGLYPH",
                value: 0x8,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_HORIZONTAL_INTERLACED",
                value: 0x9,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_SIDE_FIELD",
                value: 0xA,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_SUB_FIELD",
                value: 0xB,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_CHECKERBOARD",
                value: 0xC,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_INVERSE_CHECKERBOARD",
                value: 0xD,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_TRIDELITY_SL",
                value: 0xE,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_TRIDELITY_MV",
                value: 0xF,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_SEEFRONT",
                value: 0x10,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_STEREO_MIRROR",
                value: 0x11,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_FRAME_SEQUENTIAL",
                value: 0x12,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_AUTODETECT_PASSIVE_MODE",
                value: 0x13,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_AEGIS_DT_FRAME_SEQUENTIAL",
                value: 0x14,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_OEM_EMITTER_FRAME_SEQUENTIAL",
                value: 0x15,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_DP_INBAND",
                value: 0x16,
            },
            ConstantValue {
                symbol: "WKS_API_STEREO_MODE_DEFAULT_GL",
                value: 0x3,
            },
        ],
    },
    ConstantSetting {
        id: 0x112493BD,
        esetting_name: "WKS_STEREO_DONGLE_SUPPORT_ID",
        display_name: Some("Stereo - Dongle Support"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "WKS_STEREO_DONGLE_SUPPORT_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "WKS_STEREO_DONGLE_SUPPORT_DAC",
                value: 0x1,
            },
            ConstantValue {
                symbol: "WKS_STEREO_DONGLE_SUPPORT_DLP",
                value: 0x2,
            },
        ],
    },
    ConstantSetting {
        id: 0x11AA9E99,
        esetting_name: "WKS_STEREO_SUPPORT_ID",
        display_name: Some("Stereo - Enable"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "WKS_STEREO_SUPPORT_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "WKS_STEREO_SUPPORT_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x11333333,
        esetting_name: "WKS_STEREO_SWAP_MODE_ID",
        display_name: Some("Stereo - swap mode"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "WKS_STEREO_SWAP_MODE_APPLICATION_CONTROL",
                value: 0x0,
            },
            ConstantValue {
                symbol: "WKS_STEREO_SWAP_MODE_PER_EYE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "WKS_STEREO_SWAP_MODE_PER_EYE_PAIR",
                value: 0x2,
            },
            ConstantValue {
                symbol: "WKS_STEREO_SWAP_MODE_LEGACY_BEHAVIOR",
                value: 0x3,
            },
            ConstantValue {
                symbol: "WKS_STEREO_SWAP_MODE_PER_EYE_FOR_SWAP_GROUP",
                value: 0x4,
            },
        ],
    },
    ConstantSetting {
        id: 0x00667329,
        esetting_name: "AO_MODE_ID",
        display_name: Some("Ambient Occlusion"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AO_MODE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AO_MODE_LOW",
                value: 0x1,
            },
            ConstantValue {
                symbol: "AO_MODE_MEDIUM",
                value: 0x2,
            },
            ConstantValue {
                symbol: "AO_MODE_HIGH",
                value: 0x3,
            },
        ],
    },
    ConstantSetting {
        id: 0x00664339,
        esetting_name: "AO_MODE_ACTIVE_ID",
        display_name: Some("NVIDIA Predefined Ambient Occlusion Usage"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AO_MODE_ACTIVE_DISABLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AO_MODE_ACTIVE_ENABLED",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x00638E8F,
        esetting_name: "AUTO_LODBIASADJUST_ID",
        display_name: Some("Texture filtering - Driver Controlled LOD Bias"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "AUTO_LODBIASADJUST_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "AUTO_LODBIASADJUST_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x00B65E72,
        esetting_name: "EXPORT_PERF_COUNTERS_DX9_ONLY_ID",
        display_name: Some("Export Performance Counters for DX9 only"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "EXPORT_PERF_COUNTERS_DX9_ONLY_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "EXPORT_PERF_COUNTERS_DX9_ONLY_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x00DB1337,
        esetting_name: "ICAFE_LOGO_CONFIG_ID",
        display_name: Some("ICafe Settings"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x00738E8F,
        esetting_name: "LODBIASADJUST_ID",
        display_name: Some("Texture filtering - LOD Bias"),
        default_value: Some(0x0),
        values: &[
            ConstantValue {
                symbol: "LODBIASADJUST_MIN",
                value: 0xFFFFFF80,
            },
            ConstantValue {
                symbol: "LODBIASADJUST_MAX",
                value: 0x80,
            },
        ],
    },
    ConstantSetting {
        id: 0x0098C1AC,
        esetting_name: "MAXWELL_B_SAMPLE_INTERLEAVE_ID",
        display_name: Some("Enable sample interleaving (MFAA)"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "MAXWELL_B_SAMPLE_INTERLEAVE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "MAXWELL_B_SAMPLE_INTERLEAVE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x007BA09E,
        esetting_name: "PRERENDERLIMIT_ID",
        display_name: Some("Maximum pre-rendered frames"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PRERENDERLIMIT_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PRERENDERLIMIT_MAX",
                value: 0xFF,
            },
            ConstantValue {
                symbol: "PRERENDERLIMIT_APP_CONTROLLED",
                value: 0x0,
            },
        ],
    },
    ConstantSetting {
        id: 0x00D74EF6,
        esetting_name: "PS_OFFLINE_SHADER_COMPILER_ID",
        display_name: Some("Offline Shader Compile"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_OFFLINE_SHADER_COMPILER_OFF",
                value: 0x7184358,
            },
            ConstantValue {
                symbol: "PS_OFFLINE_SHADER_COMPILER_ON",
                value: 0x64318112,
            },
        ],
    },
    ConstantSetting {
        id: 0x00198FFF,
        esetting_name: "PS_SHADERDISKCACHE_ID",
        display_name: Some("Shader Cache"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_SHADERDISKCACHE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_SHADERDISKCACHE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x0019A002,
        esetting_name: "PS_SHADERDISKCACHE_DLL_PATH_WCHAR_ID",
        display_name: Some("shader cache path to dll"),
        default_value: None,
        values: &[],
    },
    ConstantSetting {
        id: 0x00AC8497,
        esetting_name: "PS_SHADERDISKCACHE_MAX_SIZE_ID",
        display_name: Some("Shader disk cache maximum size"),
        default_value: Some(0x4000),
        values: &[
            ConstantValue {
                symbol: "PS_SHADERDISKCACHE_MAX_SIZE_MIN",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_SHADERDISKCACHE_MAX_SIZE_MAX",
                value: 0xFFFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x00E73211,
        esetting_name: "PS_TEXFILTER_ANISO_OPTS2_ID",
        display_name: Some("Texture filtering - Anisotropic sample optimization"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_TEXFILTER_ANISO_OPTS2_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_TEXFILTER_ANISO_OPTS2_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x0084CD70,
        esetting_name: "PS_TEXFILTER_BILINEAR_IN_ANISO_ID",
        display_name: Some("Texture filtering - Anisotropic filter optimization"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_TEXFILTER_BILINEAR_IN_ANISO_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_TEXFILTER_BILINEAR_IN_ANISO_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x002ECAF2,
        esetting_name: "PS_TEXFILTER_DISABLE_TRILIN_SLOPE_ID",
        display_name: Some("Texture filtering - Trilinear optimization"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_TEXFILTER_DISABLE_TRILIN_SLOPE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_TEXFILTER_DISABLE_TRILIN_SLOPE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x0019BB68,
        esetting_name: "PS_TEXFILTER_NO_NEG_LODBIAS_ID",
        display_name: Some("Texture filtering - Negative LOD bias"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "PS_TEXFILTER_NO_NEG_LODBIAS_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "PS_TEXFILTER_NO_NEG_LODBIAS_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x00CE2691,
        esetting_name: "QUALITY_ENHANCEMENTS_ID",
        display_name: Some("Texture filtering - Quality"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENTS_HIGHQUALITY",
                value: 0xFFFFFFF6,
            },
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENTS_QUALITY",
                value: 0x0,
            },
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENTS_PERFORMANCE",
                value: 0xA,
            },
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENTS_HIGHPERFORMANCE",
                value: 0x14,
            },
        ],
    },
    ConstantSetting {
        id: 0x00CE2692,
        esetting_name: "QUALITY_ENHANCEMENT_SUBSTITUTION_ID",
        display_name: Some("Texture filtering - Quality Substitution"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENT_SUBSTITUTION_NO_SUBSTITUTION",
                value: 0x0,
            },
            ConstantValue {
                symbol: "QUALITY_ENHANCEMENT_SUBSTITUTION_HIGHQUALITY_BECOMES_QUALITY",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x0064B541,
        esetting_name: "REFRESH_RATE_OVERRIDE_ID",
        display_name: Some("Preferred refresh rate"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "REFRESH_RATE_OVERRIDE_APPLICATION_CONTROLLED",
                value: 0x0,
            },
            ConstantValue {
                symbol: "REFRESH_RATE_OVERRIDE_HIGHEST_AVAILABLE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "REFRESH_RATE_OVERRIDE_LOW_LATENCY_RR_MASK",
                value: 0xFF0,
            },
        ],
    },
    ConstantSetting {
        id: 0x00AE785C,
        esetting_name: "SET_POWER_THROTTLE_FOR_PCIe_COMPLIANCE_ID",
        display_name: Some("PowerThrottle"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SET_POWER_THROTTLE_FOR_PCIe_COMPLIANCE_OFF",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SET_POWER_THROTTLE_FOR_PCIe_COMPLIANCE_ON",
                value: 0x1,
            },
        ],
    },
    ConstantSetting {
        id: 0x00AB8687,
        esetting_name: "SET_VAB_DATA_ID",
        display_name: Some("VAB Default Data"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "SET_VAB_DATA_ZERO",
                value: 0x0,
            },
            ConstantValue {
                symbol: "SET_VAB_DATA_UINT_ONE",
                value: 0x1,
            },
            ConstantValue {
                symbol: "SET_VAB_DATA_FLOAT_ONE",
                value: 0x3F800000,
            },
            ConstantValue {
                symbol: "SET_VAB_DATA_FLOAT_POS_INF",
                value: 0x7F800000,
            },
            ConstantValue {
                symbol: "SET_VAB_DATA_FLOAT_NAN",
                value: 0x7FC00000,
            },
            ConstantValue {
                symbol: "SET_VAB_DATA_USE_API_DEFAULTS",
                value: 0xFFFFFFFF,
            },
        ],
    },
    ConstantSetting {
        id: 0x00A879CF,
        esetting_name: "VSYNCMODE_ID",
        display_name: Some("Vertical Sync"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VSYNCMODE_PASSIVE",
                value: 0x60925292,
            },
            ConstantValue {
                symbol: "VSYNCMODE_FORCEOFF",
                value: 0x8416747,
            },
            ConstantValue {
                symbol: "VSYNCMODE_FORCEON",
                value: 0x47814940,
            },
            ConstantValue {
                symbol: "VSYNCMODE_FLIPINTERVAL2",
                value: 0x32610244,
            },
            ConstantValue {
                symbol: "VSYNCMODE_FLIPINTERVAL3",
                value: 0x71271021,
            },
            ConstantValue {
                symbol: "VSYNCMODE_FLIPINTERVAL4",
                value: 0x13245256,
            },
            ConstantValue {
                symbol: "VSYNCMODE_VIRTUAL",
                value: 0x18888888,
            },
        ],
    },
    ConstantSetting {
        id: 0x005A375C,
        esetting_name: "VSYNCTEARCONTROL_ID",
        display_name: Some("Vertical Sync Tear Control"),
        default_value: None,
        values: &[
            ConstantValue {
                symbol: "VSYNCTEARCONTROL_DISABLE",
                value: 0x96861077,
            },
            ConstantValue {
                symbol: "VSYNCTEARCONTROL_ENABLE",
                value: 0x99941284,
            },
        ],
    },
];
