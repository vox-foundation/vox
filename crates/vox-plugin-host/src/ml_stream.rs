//! Host-side plumbing for [`MlBackend::run_inference_streaming`], so callers pass a plain
//! Rust closure instead of building an abi_stable `TokenSink` trait object themselves.

use abi_stable::{RMut, erased_types::TD_Opaque, std_types::RBox, std_types::RStr};
use vox_plugin_api::extensions::ml_backend::{
    MlBackend_TO, MlModelHandle, TokenSink, TokenSink_TO,
};

struct ClosureSink<'a>(&'a mut dyn FnMut(&str) -> bool);

impl TokenSink for ClosureSink<'_> {
    fn on_token(&mut self, piece: RStr<'_>) -> bool {
        (self.0)(piece.as_str())
    }
}

/// Run one streaming inference. `on_token` gets each decoded piece and returns `false` to
/// stop generation. Returns the backend's result JSON (the same shape as `run_inference`).
/// A backend without streaming support calls `on_token` zero times.
pub fn run_inference_streaming(
    backend: &MlBackend_TO<'static, RBox<()>>,
    handle: &MlModelHandle,
    prompt_json: &str,
    on_token: &mut dyn FnMut(&str) -> bool,
) -> Result<String, String> {
    let mut sink = ClosureSink(on_token);
    let sink_to: TokenSink_TO<'_, RMut<'_, ()>> = TokenSink_TO::from_ptr(&mut sink, TD_Opaque);
    backend
        .run_inference_streaming(handle, RStr::from(prompt_json), sink_to)
        .into_result()
        .map(|s| s.into_string())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::run_inference_streaming;
    use abi_stable::{RMut, erased_types::TD_Opaque, std_types::*};
    use vox_plugin_api::extensions::ml_backend::{
        MlBackend, MlBackend_TO, MlModelHandle, TokenSink_TO,
    };

    struct ThreePieces;

    impl MlBackend for ThreePieces {
        fn load_model(&self, _p: RStr<'_>) -> RResult<RBox<MlModelHandle>, RBoxError> {
            RResult::ROk(RBox::new(MlModelHandle { opaque: 0 }))
        }
        fn train_step(&self, _m: &MlModelHandle, _b: RStr<'_>) -> RResult<RString, RBoxError> {
            RResult::ROk(RString::new())
        }
        fn eval_step(&self, _m: &MlModelHandle, _b: RStr<'_>) -> RResult<RString, RBoxError> {
            RResult::ROk(RString::new())
        }
        fn save_checkpoint(&self, _m: &MlModelHandle, _d: RStr<'_>) -> RResult<(), RBoxError> {
            RResult::ROk(())
        }
        fn run_full_training(&self, _c: RStr<'_>) -> RResult<RString, RBoxError> {
            RResult::ROk(RString::new())
        }
        fn run_inference(&self, _m: &MlModelHandle, _p: RStr<'_>) -> RResult<RString, RBoxError> {
            RResult::ROk(RString::from("whole"))
        }
        fn run_inference_streaming(
            &self,
            _m: &MlModelHandle,
            p: RStr<'_>,
            mut sink: TokenSink_TO<'_, RMut<'_, ()>>,
        ) -> RResult<RString, RBoxError> {
            let mut n = 0;
            for piece in ["x", "y", "z"] {
                n += 1;
                if !sink.on_token(RStr::from(piece)) {
                    break;
                }
            }
            RResult::ROk(RString::from(format!("{}:{n}", p.as_str())))
        }
        fn merge_adapter(
            &self,
            _b: RStr<'_>,
            _a: RStr<'_>,
            _d: RStr<'_>,
        ) -> RResult<(), RBoxError> {
            RResult::ROk(())
        }
    }

    #[test]
    fn closure_receives_pieces_and_can_stop_generation() {
        let backend: MlBackend_TO<'static, RBox<()>> =
            MlBackend_TO::from_value(ThreePieces, TD_Opaque);
        let handle = MlModelHandle { opaque: 0 };
        let mut seen = Vec::new();
        let out = run_inference_streaming(&backend, &handle, "p", &mut |piece| {
            seen.push(piece.to_string());
            seen.len() < 2
        })
        .unwrap();
        assert_eq!(seen, ["x", "y"]);
        assert_eq!(out, "p:2");
    }
}
