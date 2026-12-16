//! Select within each engine's registry. Vulkan adapter indices are not ggml indices.

#[cfg(any(feature = "gpu-vulkan", test))]
pub(crate) fn prefer_discrete<T>(devices: impl Iterator<Item = (T, bool)>) -> Option<T> {
    devices
        .min_by_key(|(_, integrated)| *integrated)
        .map(|(device, _)| device)
}

pub(crate) fn enabled() -> bool {
    std::env::var_os("COXINHA_SPEECH_CPU").as_deref() != Some(std::ffi::OsStr::new("1"))
}

#[cfg(feature = "gpu-vulkan")]
pub(crate) fn whisper_device() -> Option<i32> {
    use whisper_rs::whisper_rs_sys as sys;
    if !enabled() {
        return None;
    }
    // SAFETY: ggml owns these process-lifetime handles. Only query devices in
    // the registered range. whisper.cpp numbers just the GPU and IGPU entries.
    let kinds = unsafe {
        (0..sys::ggml_backend_dev_count()).filter_map(|index| {
            let device = sys::ggml_backend_dev_get(index);
            if device.is_null() {
                return None;
            }
            match sys::ggml_backend_dev_type(device) {
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU => Some(false),
                sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU => Some(true),
                _ => None,
            }
        })
    };
    prefer_discrete(kinds.enumerate()).and_then(|index| index.try_into().ok())
}

#[cfg(not(feature = "gpu-vulkan"))]
pub(crate) fn whisper_device() -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hybrid_device_selection_keeps_runtime_ordinals() {
        assert_eq!(
            prefer_discrete([(0, true), (1, false), (2, false)].into_iter()),
            Some(1)
        );
        assert_eq!(prefer_discrete([(0, true)].into_iter()), Some(0));
        assert_eq!(prefer_discrete(std::iter::empty::<(usize, bool)>()), None);
    }
}
