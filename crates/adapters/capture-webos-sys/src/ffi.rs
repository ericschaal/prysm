//! Layouts from tv-native-apis (see LICENSE.tv-native-apis), generated from
//! `native/vtCaptureApi_c.h` and `native/halgal.h`.

#[allow(non_camel_case_types, clippy::undocumented_unsafe_blocks)]
mod native {
    include!("generated/vtcapture.rs");
}

#[allow(
    non_camel_case_types,
    non_snake_case,
    clippy::undocumented_unsafe_blocks
)]
mod hal {
    include!("generated/halgal.rs");
}

pub(super) use hal::{
    HAL_GAL_SURFACE as Surface, HalCaptureFrameBuffer, HalCreateSurface, HalDestroySurface, HalInit,
};

#[cfg(test)]
pub(super) use native::VT_REGION as Region;
pub(super) use native::{
    _LibVtCaptureBufferInfo as BufferInfo, _LibVtCapturePlaneInfo as PlaneInfo,
    _LibVtCaptureProperties as Properties, VT_RESOLUTION as Resolution, VtCreate,
    VtCurrentCaptureBuffInfo, VtFinalize, VtInit, VtPlaneInfo, VtPostprocess, VtPreprocess,
    VtProcess, VtRelease, VtStop, prysm_vt_buffer, prysm_vt_client, prysm_vt_create, prysm_vt_init,
    prysm_vt_plane, prysm_vt_preprocess, prysm_vt_release,
};

/// A loaded vendor entry point: the non-null form of its generated type.
pub(super) type Entry<T> = <T as Nullable>::Function;

/// A generated function pointer type, which bindgen makes nullable.
pub(super) trait Nullable {
    type Function;
}

impl<F> Nullable for Option<F> {
    type Function = F;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        ffi::CStr,
        mem::{offset_of, size_of},
        ptr,
    };

    #[allow(non_camel_case_types)]
    mod abi {
        include!("generated/abi.rs");
    }
    use abi::{
        prysm_abi_layout, prysm_test_throw_call, prysm_test_throw_create, prysm_test_throw_release,
    };

    #[test]
    fn layouts_match_the_native_headers() {
        let expected = [
            size_of::<Properties>(),
            offset_of!(Properties, frm),
            size_of::<PlaneInfo>(),
            offset_of!(PlaneInfo, activeregion),
            size_of::<BufferInfo>(),
            offset_of!(BufferInfo, size0),
            size_of::<Surface>(),
            offset_of!(Surface, physicalAddress),
            offset_of!(Surface, pitch),
            offset_of!(Surface, height),
            offset_of!(Surface, pixelFormat),
            offset_of!(Surface, paletteInfo),
            offset_of!(Surface, property),
            offset_of!(Surface, vendorData),
        ];
        let mut actual = [0; 14];
        // SAFETY: C++ writes exactly 14 size_t entries into this array.
        unsafe {
            prysm_abi_layout(actual.as_mut_ptr());
        }
        assert_eq!(actual, expected);
    }

    #[test]
    fn native_exceptions_never_cross_into_rust() {
        let mut error = [0; 512];
        let mut driver = ptr::null_mut();
        // SAFETY: the test functions throw before accessing arguments; their
        // actual signatures match the operation selected in the C++ bridge;
        // each message fits the buffer's 512 bytes.
        unsafe {
            assert_eq!(
                prysm_vt_create(
                    Some(prysm_test_throw_create),
                    &raw mut driver,
                    error.as_mut_ptr(),
                    error.len()
                ),
                -1000
            );
            assert!(
                CStr::from_ptr(error.as_ptr())
                    .to_str()
                    .unwrap()
                    .contains("LSRegisterPubPriv")
            );
            assert_eq!(
                prysm_vt_client(
                    Some(prysm_test_throw_call),
                    driver,
                    ptr::null_mut(),
                    error.as_mut_ptr(),
                    error.len()
                ),
                -1000
            );
            assert_eq!(
                CStr::from_ptr(error.as_ptr()).to_str().unwrap(),
                "native call failed"
            );
            let mut short = [1; 7];
            assert_eq!(
                prysm_vt_release(
                    Some(prysm_test_throw_release),
                    driver,
                    short.as_mut_ptr(),
                    short.len()
                ),
                -1000
            );
            assert_eq!(CStr::from_ptr(short.as_ptr()).to_str().unwrap(), "native");
        }
    }
}
