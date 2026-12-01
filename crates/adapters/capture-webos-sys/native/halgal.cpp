// The HAL GAL entry points Rust loads, typed by their prototypes in the vendor
// header. Only bindgen reads this file (webos-luna-sys/codegen); nothing calls
// HAL GAL from C++, so the build does not compile it.
#include "halgal.h"

using HalInit = decltype(&HAL_GAL_Init);
using HalCreateSurface = decltype(&HAL_GAL_CreateSurface);
using HalCaptureFrameBuffer = decltype(&HAL_GAL_CaptureFrameBuffer);
using HalDestroySurface = decltype(&HAL_GAL_DestroySurface);
