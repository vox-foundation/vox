//! Compile-only test that the MlBackend trait shape is sabi-stable.
//! Runtime behavior is exercised in vox-plugin-mens-candle-cuda's tests.

use abi_stable::{RMut, erased_types::TD_Opaque, std_types::*};
use vox_plugin_api::extensions::ml_backend::{
    ML_BACKEND_REVISION, MlBackend, MlBackend_TO, MlModelHandle, TokenSink, TokenSink_TO,
};

#[test]
fn revision_constant_is_five() {
    assert_eq!(ML_BACKEND_REVISION, 5);
}

struct DummyBackend;

impl MlBackend for DummyBackend {
    fn load_model(&self, _path: RStr<'_>) -> RResult<RBox<MlModelHandle>, RBoxError> {
        RResult::ROk(RBox::new(MlModelHandle { opaque: 0 }))
    }
    fn train_step(&self, _model: &MlModelHandle, _batch: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn eval_step(&self, _model: &MlModelHandle, _batch: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn save_checkpoint(&self, _model: &MlModelHandle, _dest: RStr<'_>) -> RResult<(), RBoxError> {
        RResult::ROk(())
    }
    fn run_full_training(&self, _config_json: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn run_inference(
        &self,
        _model: &MlModelHandle,
        _prompt_json: RStr<'_>,
    ) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn merge_adapter(
        &self,
        _base_path: RStr<'_>,
        _adapter_path: RStr<'_>,
        _dest_path: RStr<'_>,
    ) -> RResult<(), RBoxError> {
        RResult::ROk(())
    }
}

#[test]
fn dummy_backend_constructs_as_trait_object() {
    let _: MlBackend_TO<'static, RBox<()>> = MlBackend_TO::from_value(DummyBackend, TD_Opaque);
}

/// Collects every piece it is handed; refuses further pieces after `limit`.
struct CollectSink {
    pieces: Vec<String>,
    limit: usize,
}

impl TokenSink for CollectSink {
    fn on_token(&mut self, piece: RStr<'_>) -> bool {
        self.pieces.push(piece.as_str().to_string());
        self.pieces.len() < self.limit
    }
}

#[test]
fn default_streaming_falls_back_to_run_inference_without_emitting() {
    let backend: MlBackend_TO<'static, RBox<()>> =
        MlBackend_TO::from_value(DummyBackend, TD_Opaque);
    let handle = MlModelHandle { opaque: 0 };
    let mut sink = CollectSink {
        pieces: vec![],
        limit: usize::MAX,
    };
    let out = backend
        .run_inference_streaming(
            &handle,
            RStr::from("{}"),
            TokenSink_TO::from_ptr(&mut sink, TD_Opaque),
        )
        .unwrap();
    assert_eq!(out.as_str(), "{}");
    assert!(
        sink.pieces.is_empty(),
        "a backend without streaming emits nothing; the host sends the whole text"
    );
}

struct StreamingBackend;

impl MlBackend for StreamingBackend {
    fn load_model(&self, _path: RStr<'_>) -> RResult<RBox<MlModelHandle>, RBoxError> {
        RResult::ROk(RBox::new(MlModelHandle { opaque: 0 }))
    }
    fn train_step(&self, _m: &MlModelHandle, _b: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn eval_step(&self, _m: &MlModelHandle, _b: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn save_checkpoint(&self, _m: &MlModelHandle, _d: RStr<'_>) -> RResult<(), RBoxError> {
        RResult::ROk(())
    }
    fn run_full_training(&self, _c: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn run_inference(&self, _m: &MlModelHandle, _p: RStr<'_>) -> RResult<RString, RBoxError> {
        RResult::ROk(RString::from("{}"))
    }
    fn run_inference_streaming(
        &self,
        _m: &MlModelHandle,
        _p: RStr<'_>,
        mut sink: TokenSink_TO<'_, RMut<'_, ()>>,
    ) -> RResult<RString, RBoxError> {
        let mut sent = 0;
        for piece in ["a", "b", "c"] {
            sent += 1;
            if !sink.on_token(RStr::from(piece)) {
                break;
            }
        }
        RResult::ROk(RString::from(format!("{{\"sent\":{sent}}}")))
    }
    fn merge_adapter(&self, _b: RStr<'_>, _a: RStr<'_>, _d: RStr<'_>) -> RResult<(), RBoxError> {
        RResult::ROk(())
    }
}

#[test]
fn streaming_backend_delivers_pieces_across_the_trait_object_and_honours_stop() {
    let backend: MlBackend_TO<'static, RBox<()>> =
        MlBackend_TO::from_value(StreamingBackend, TD_Opaque);
    let handle = MlModelHandle { opaque: 0 };
    let mut sink = CollectSink {
        pieces: vec![],
        limit: 2,
    };
    let out = backend
        .run_inference_streaming(
            &handle,
            RStr::from("{}"),
            TokenSink_TO::from_ptr(&mut sink, TD_Opaque),
        )
        .unwrap();
    assert_eq!(
        sink.pieces,
        vec!["a", "b"],
        "the sink's `false` stops generation"
    );
    assert_eq!(out.as_str(), "{\"sent\":2}");
}
