//! Safe tensor model handles and archive-format validation for `std.tensor`.
//!
//! Permits `.pt2` (`torch.export`), `.safetensors`, and `.onnx` model archives;
//! `torch.load` and pickle archives (`.pt`, `.pth`, `.pkl`, `.pickle`) are permanently denied.

use std::path::Path;

/// Safe model archive formats permitted by `std.tensor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelFormat {
    /// PyTorch `torch.export` exported program archive (`.pt2`).
    Pt2,
    /// SafeTensors binary tensor container (`.safetensors`).
    Safetensors,
    /// Open Neural Network Exchange graph (`.onnx`).
    Onnx,
}

/// Validate a tensor model path extension, accepting `.pt2`, `.safetensors`, and `.onnx`
/// while permanently rejecting pickle-backed formats (`.pt`, `.pth`, `.pkl`, `.pickle`).
pub fn validate_model_path(path: &str) -> Result<ModelFormat, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("py: tensor model path must not be empty".to_string());
    }
    let ext = Path::new(trimmed)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("pt2") => Ok(ModelFormat::Pt2),
        Some("safetensors") => Ok(ModelFormat::Safetensors),
        Some("onnx") => Ok(ModelFormat::Onnx),
        Some("pt" | "pth" | "pkl" | "pickle") => Err(format!(
            "py: torch.load and pickle archives are denied (`{trimmed}`); use `.safetensors`, `.onnx`, or `.pt2` instead"
        )),
        _ => Err(format!(
            "py: unsupported tensor model format for `{trimmed}`; expected `.pt2`, `.safetensors`, or `.onnx` (pickle archives are denied)"
        )),
    }
}

/// Opaque exported PyTorch model handle executed in the Python worker on CPU (default).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedModel {
    pub path: String,
    pub device: String,
}

impl ExportedModel {
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            device: "cpu".to_string(),
        }
    }

    #[must_use]
    pub fn to_device(&self, device: impl Into<String>) -> Self {
        Self {
            path: self.path.clone(),
            device: device.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ExportedModel, ModelFormat, validate_model_path};

    #[test]
    fn validate_model_path_accepts_safe_formats() {
        assert_eq!(validate_model_path("models/net.pt2"), Ok(ModelFormat::Pt2));
        assert_eq!(
            validate_model_path("weights/llama.safetensors"),
            Ok(ModelFormat::Safetensors)
        );
        assert_eq!(
            validate_model_path("graph/encoder.onnx"),
            Ok(ModelFormat::Onnx)
        );
        assert_eq!(
            validate_model_path("CASE/MODEL.SAFETENSORS"),
            Ok(ModelFormat::Safetensors)
        );
        assert_eq!(
            validate_model_path("dir.pt/model.ONNX"),
            Ok(ModelFormat::Onnx)
        );
    }

    #[test]
    fn validate_model_path_rejects_pickle_and_unknown_extensions() {
        for bad in [
            "weights.pt",
            "weights.pth",
            "weights.pkl",
            "weights.pickle",
            "MODEL.PTH",
        ] {
            let err = validate_model_path(bad).expect_err("pickle extension must be rejected");
            assert!(
                err.contains("pickle archives are denied"),
                "unexpected error for {bad}: {err}"
            );
        }
        assert!(validate_model_path("").is_err());
        assert!(validate_model_path("   ").is_err());
        assert!(validate_model_path("weights.bin").is_err());
        assert!(validate_model_path(".pt2").is_err());
    }

    #[test]
    fn exported_model_defaults_to_cpu_and_clones_on_to_device() {
        let m = ExportedModel::new("model.onnx");
        assert_eq!(m.device, "cpu");
        let gpu = m.to_device("webgpu");
        assert_eq!(gpu.path, "model.onnx");
        assert_eq!(gpu.device, "webgpu");
        assert_eq!(m.device, "cpu");
    }
}
