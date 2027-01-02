//! Phase 782 (`P782-03`): Differential equivalence & `CDX-02` crypto verification suite
//! for the canonical `@place(compute)` WASM compute plane.
//!
//! Verifies:
//! 1. Lossless `i64` arithmetic above IEEE-754 `MAX_SAFE_INTEGER` (`2^53 - 1`) across native Rust,
//!    Vox `Interpreter`, and emitted `wasm-compute/src/lib.rs` C-ABI signatures.
//! 2. Exact `Decimal` (`0.1 + 0.2 == 0.3`) bit identity across `rust_decimal::Decimal` and Vox `dec`.
//! 3. Nested ADT `match` evaluation equivalence between native Rust and Vox `Interpreter`.
//! 4. Deterministic `vox_crypto::facades` BLAKE3 (`secure_hash`), SHA3-256 (`compliance_hash`),
//!    and fixed-nonce ChaCha20-Poly1305 (`encrypt_with_nonce` / `decrypt_with_nonce`) vectors.
//! 5. Randomized `OsRng`-nonce AEAD (`encrypt` / `decrypt` & `encrypt_with_aad` / `decrypt_with_aad`)
//!    verified via decrypt/auth round-trips + 1-bit tamper rejection (never asserting byte-for-byte
//!    ciphertext equality on randomized nonces, per Codex `CDX-02`).
//! 6. Zero-cost empty bundle when `@place(compute)` is absent, and complete 3-artifact emission when present.

use rust_decimal::Decimal;
use vox_codegen::wasm_compute::{collect_compute_fn_names, emit_wasm_compute_artifacts};
use vox_compiler::eval::Interpreter;
use vox_compiler::eval::value::VoxValue;
use vox_compiler::hir::{HirModule, lower_module};
use vox_compiler::lexer::lex;
use vox_compiler::parser::parse;
use vox_crypto::facades::{
    CHACHA20POLY1305_NONCE_LEN, SymKey, compliance_hash, decrypt, decrypt_with_aad,
    decrypt_with_nonce, encrypt, encrypt_with_aad, encrypt_with_nonce, generate_sym_key,
    hash_fast_hex, hex_encode, secure_hash,
};

fn parse_and_lower(source: &str) -> HirModule {
    let module = parse(lex(source)).expect("Vox test source must parse cleanly");
    lower_module(&module)
}

#[test]
fn i64_precision_above_2_pow_53_minus_1_is_exact_unlike_ieee754_f64() {
    const ABOVE_MAX_SAFE: i64 = 9_007_199_254_740_993_i64;
    const EXPECTED: i64 = 9_007_199_254_740_995_i64;

    // 1. Native Rust / WASM i64 exact addition
    let rust_sum = ABOVE_MAX_SAFE + 2_i64;
    assert_eq!(rust_sum, EXPECTED);

    // Contrast IEEE-754 double-precision float loss (JS `Number` without lossless i64/BigInt):
    // 9_007_199_254_740_993 rounds to 9_007_199_254_740_992.0 in f64, losing 1 LSB.
    let ieee754_lossy = ((ABOVE_MAX_SAFE as f64) + 2.0_f64) as i64;
    assert_ne!(
        ieee754_lossy, EXPECTED,
        "IEEE-754 f64 loses precision above 2^53 - 1"
    );

    // 2. Vox Interpreter differential check on `@place(compute)` fn
    let hir = parse_and_lower(
        r#"
@pure
@place(compute)
fn add_above_safe_integer(a: int, b: int) to int {
    return a + b
}
"#,
    );
    let mut interp = Interpreter::new(10_000);
    interp.run_module(&hir).expect("run_module");
    let vox_result = interp
        .call(
            "add_above_safe_integer",
            vec![VoxValue::Int(ABOVE_MAX_SAFE), VoxValue::Int(2)],
        )
        .expect("call add_above_safe_integer");

    match vox_result {
        VoxValue::Int(vox_sum) => {
            assert_eq!(vox_sum, EXPECTED);
            assert_eq!(
                vox_sum.to_le_bytes(),
                rust_sum.to_le_bytes(),
                "8-byte little-endian i64 representation must be bit-identical"
            );
        }
        other => panic!("expected VoxValue::Int, got {other:?}"),
    }

    // 3. Emitted WASM C-ABI uses lossless `i64`
    let artifacts = emit_wasm_compute_artifacts(&hir);
    let lib_rs = artifacts
        .files
        .get("wasm-compute/src/lib.rs")
        .expect("emitted lib.rs");
    assert!(
        lib_rs.contains("pub extern \"C\" fn add_above_safe_integer(a: i64, b: i64) -> i64"),
        "WASM C-ABI export must preserve lossless i64: {lib_rs}"
    );
}

#[test]
fn decimal_exact_arithmetic_matches_across_rust_and_vox_interp() {
    let a = Decimal::from_str_exact("0.1").expect("0.1");
    let b = Decimal::from_str_exact("0.2").expect("0.2");
    let expected = Decimal::from_str_exact("0.3").expect("0.3");
    let rust_sum = a + b;
    assert_eq!(rust_sum, expected, "0.1 + 0.2 must equal 0.3 exactly");

    // Contrast IEEE-754 float inaccuracy (`0.30000000000000004`)
    assert_ne!((0.1_f64 + 0.2_f64).to_bits(), 0.3_f64.to_bits());

    // Differential check against Vox `dec` evaluation on `@place(compute)` fn
    let hir = parse_and_lower(
        r#"
@pure
@place(compute)
fn exact_decimal_total() to dec {
    let x: dec = 0.1dec
    let y: dec = 0.2dec
    return x + y
}

@pure
@place(compute)
fn high_precision_decimal(a: dec) to dec {
    return a + 0.123456789012dec
}
"#,
    );
    let mut interp = Interpreter::new(10_000);
    interp.run_module(&hir).expect("run_module");
    let vox_val = interp
        .call("exact_decimal_total", vec![])
        .expect("call exact_decimal_total");

    match vox_val {
        VoxValue::Decimal(vox_dec) => {
            assert_eq!(vox_dec, rust_sum);
            assert_eq!(
                vox_dec.serialize(),
                rust_sum.serialize(),
                "16-byte serialized Decimal representation must be bit-identical"
            );
        }
        other => panic!("expected VoxValue::Decimal, got {other:?}"),
    }

    let artifacts = emit_wasm_compute_artifacts(&hir);
    assert!(
        artifacts.diagnostics.is_empty(),
        "unexpected wasm_compute diagnostics: {:?}",
        artifacts.diagnostics
    );
    let lib_rs = &artifacts.files["wasm-compute/src/lib.rs"];
    assert!(lib_rs.contains("__vox_wasm_unpack_decimal(a)"));
    assert!(lib_rs.contains("__vox_wasm_pack_utf8("));
    assert!(lib_rs.contains("0.123456789012"));
    assert!(
        !lib_rs.contains("Decimal::from(1_000_000_i64)"),
        "Decimal ABI must not truncate to scale 6: {lib_rs}"
    );
    let loader_ts = &artifacts.files["src/vox-wasm-compute.ts"];
    assert!(loader_ts.contains("encodeDecimalToWasm"));
    assert!(loader_ts.contains("decodeDecimalFromWasm"));
}

#[test]
fn nested_adt_match_differential_equivalence() {
    #[derive(Clone, Copy)]
    enum LedgerOp {
        Credit(i64),
        Split(i64, i64),
        Void,
    }

    fn eval_rust_op(op: LedgerOp) -> i64 {
        match op {
            LedgerOp::Credit(amount) => amount,
            LedgerOp::Split(primary, fee) => primary - fee,
            LedgerOp::Void => 0,
        }
    }

    let hir = parse_and_lower(
        r#"
type LedgerOp =
    | Credit(amount: int)
    | Split(primary: int, fee: int)
    | Void

@pure
@place(compute)
fn eval_op(kind: int, a: int, b: int) to int {
    let op = if kind is 1 {
        Credit(a)
    } else {
        if kind is 2 {
            Split(a, b)
        } else {
            Void
        }
    }
    return match op {
        Credit(amount) => amount
        Split(primary, fee) => primary - fee
        Void => 0
    }
}
"#,
    );

    let mut interp = Interpreter::new(20_000);
    interp.run_module(&hir).expect("run_module");

    let cases = [
        (
            1_i64,
            9_007_199_254_740_995_i64,
            0_i64,
            LedgerOp::Credit(9_007_199_254_740_995_i64),
        ),
        (
            2_i64,
            9_007_199_254_740_995_i64,
            2_i64,
            LedgerOp::Split(9_007_199_254_740_995_i64, 2_i64),
        ),
        (0_i64, 42_i64, 10_i64, LedgerOp::Void),
    ];

    for (kind, a, b, rust_op) in cases {
        let expected = eval_rust_op(rust_op);
        let got = interp
            .call(
                "eval_op",
                vec![VoxValue::Int(kind), VoxValue::Int(a), VoxValue::Int(b)],
            )
            .expect("eval_op");
        match got {
            VoxValue::Int(v) => assert_eq!(v.to_le_bytes(), expected.to_le_bytes()),
            other => panic!("expected VoxValue::Int, got {other:?}"),
        }
    }

    let artifacts = emit_wasm_compute_artifacts(&hir);
    assert!(
        artifacts.diagnostics.is_empty(),
        "nested ADT match must lower cleanly without diagnostics: {:?}",
        artifacts.diagnostics
    );
    let lib_rs = &artifacts.files["wasm-compute/src/lib.rs"];
    assert!(lib_rs.contains("pub enum LedgerOp"), "{lib_rs}");
    assert!(lib_rs.contains("match op"), "{lib_rs}");
    assert!(lib_rs.contains("LedgerOp::Credit(amount)"), "{lib_rs}");
    assert!(lib_rs.contains("LedgerOp::Split(primary, fee)"), "{lib_rs}");
    assert!(lib_rs.contains("LedgerOp::Void"), "{lib_rs}");
    assert!(!lib_rs.contains("compile_error!"), "{lib_rs}");
}

#[test]
fn vox_crypto_deterministic_blake3_sha3_and_fixed_nonce_aead_vectors() {
    // 1. BLAKE3 (`secure_hash`) determinism + official empty-input vector
    assert_eq!(
        hex_encode(&secure_hash(b"")),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    let payload = b"vox-v14-sovereign-wasm-compute-vector";
    let blake3_a = secure_hash(payload);
    let blake3_b = secure_hash(payload);
    assert_eq!(blake3_a, blake3_b, "BLAKE3 digest must be deterministic");

    // 2. SHA3-256 (`compliance_hash`) determinism + NIST empty-input vector
    assert_eq!(
        hex_encode(&compliance_hash(b"")),
        "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
    );
    let sha3_a = compliance_hash(payload);
    let sha3_b = compliance_hash(payload);
    assert_eq!(sha3_a, sha3_b, "SHA3-256 digest must be deterministic");
    assert_ne!(
        blake3_a, sha3_a,
        "BLAKE3 and SHA3-256 digests must remain distinct"
    );

    // Cross-check Vox Interpreter `crypto.hash_secure` & `crypto.hash_fast` against `vox_crypto::facades`
    let hir = parse_and_lower(
        r#"
@place(compute)
fn compute_secure_hex(msg: str) to str {
    return crypto.hash_secure(msg)
}

@place(compute)
fn compute_fast_hex(msg: str) to str {
    return crypto.hash_fast(msg)
}
"#,
    );
    let mut interp = Interpreter::new(10_000);
    interp.run_module(&hir).expect("run_module");
    let msg_str = "vox-v14-sovereign-wasm-compute-vector";

    let vox_secure = interp
        .call("compute_secure_hex", vec![VoxValue::Str(msg_str.into())])
        .expect("compute_secure_hex");
    assert_eq!(
        match vox_secure {
            VoxValue::Str(s) => s.to_string(),
            other => panic!("expected VoxValue::Str, got {other:?}"),
        },
        hex_encode(&blake3_a)
    );

    let vox_fast = interp
        .call("compute_fast_hex", vec![VoxValue::Str(msg_str.into())])
        .expect("compute_fast_hex");
    assert_eq!(
        match vox_fast {
            VoxValue::Str(s) => s.to_string(),
            other => panic!("expected VoxValue::Str, got {other:?}"),
        },
        hash_fast_hex(payload)
    );

    // 3. Fixed-nonce ChaCha20-Poly1305 AEAD vector determinism (`encrypt_with_nonce` / `decrypt_with_nonce`)
    let fixed_key = SymKey([0x5A_u8; 32]);
    let fixed_nonce = [0x11_u8; CHACHA20POLY1305_NONCE_LEN];
    let ct_1 =
        encrypt_with_nonce(&fixed_key, &fixed_nonce, payload).expect("fixed-nonce encrypt 1");
    let ct_2 =
        encrypt_with_nonce(&fixed_key, &fixed_nonce, payload).expect("fixed-nonce encrypt 2");
    assert_eq!(
        ct_1, ct_2,
        "fixed-nonce ChaCha20-Poly1305 ciphertext + Poly1305 tag must be byte-for-byte deterministic"
    );
    assert_eq!(
        ct_1.len(),
        payload.len() + 16,
        "expected 16-byte Poly1305 tag"
    );

    let pt = decrypt_with_nonce(&fixed_key, &fixed_nonce, &ct_1).expect("fixed-nonce decrypt");
    assert_eq!(pt.as_slice(), payload);
}

#[test]
fn randomized_osrng_aead_roundtrip_and_1bit_tamper_rejection_cdx02() {
    let key = generate_sym_key();
    let wrong_key = generate_sym_key();
    let plaintext = b"sovereign-browser-aead-cdx02-payload";

    // Per Codex CDX-02: `encrypt` generates a fresh 96-bit OsRng nonce per call;
    // verify fresh nonce diversity AND decrypt/auth round-trips rather than ciphertext byte equality.
    let ct_first = encrypt(&key, plaintext).expect("encrypt first");
    let ct_second = encrypt(&key, plaintext).expect("encrypt second");
    assert_ne!(
        ct_first, ct_second,
        "OsRng-nonce AEAD outputs must use distinct nonces across calls"
    );

    let recovered_first = decrypt(&key, &ct_first).expect("decrypt first");
    let recovered_second = decrypt(&key, &ct_second).expect("decrypt second");
    assert_eq!(recovered_first.as_slice(), plaintext);
    assert_eq!(recovered_second.as_slice(), plaintext);

    // Wrong symmetric key must fail authentication
    assert!(
        decrypt(&wrong_key, &ct_first).is_err(),
        "decryption under wrong key must fail Poly1305 authentication"
    );

    // 1-bit flip in encrypted payload region (right after 12-byte nonce)
    let mut tampered_payload = ct_first.clone();
    tampered_payload[CHACHA20POLY1305_NONCE_LEN] ^= 0x01;
    assert!(
        decrypt(&key, &tampered_payload).is_err(),
        "1-bit payload tamper must be rejected"
    );

    // 1-bit flip in trailing 16-byte Poly1305 authentication tag
    let mut tampered_tag = ct_first.clone();
    let last_idx = tampered_tag.len() - 1;
    tampered_tag[last_idx] ^= 0x01;
    assert!(
        decrypt(&key, &tampered_tag).is_err(),
        "1-bit auth tag tamper must be rejected"
    );

    // 1-bit flip in 12-byte nonce prefix
    let mut tampered_nonce = ct_first.clone();
    tampered_nonce[0] ^= 0x01;
    assert!(
        decrypt(&key, &tampered_nonce).is_err(),
        "1-bit nonce tamper must be rejected"
    );

    // Authenticated associated data (`encrypt_with_aad` / `decrypt_with_aad`) round-trip + 1-bit AAD tamper
    let aad = b"vox-wasm-compute-aad-v1";
    let ct_aad = encrypt_with_aad(&key, plaintext, aad).expect("encrypt_with_aad");
    let pt_aad = decrypt_with_aad(&key, &ct_aad, aad).expect("decrypt_with_aad");
    assert_eq!(pt_aad.as_slice(), plaintext);

    let mut tampered_aad = aad.to_vec();
    tampered_aad[0] ^= 0x01;
    assert!(
        decrypt_with_aad(&key, &ct_aad, &tampered_aad).is_err(),
        "1-bit AAD tamper must fail Poly1305 authentication"
    );
}

#[test]
fn emit_wasm_compute_artifacts_empty_when_absent_and_complete_when_present() {
    // 1. Zero-cost empty bundle when `@place(compute)` is absent
    let no_compute_hir = parse_and_lower(
        r#"
@pure
fn ui_formatter(count: int) to int {
    return count + 1
}
"#,
    );
    assert!(collect_compute_fn_names(&no_compute_hir).is_empty());
    let empty_bundle = emit_wasm_compute_artifacts(&no_compute_hir);
    assert!(empty_bundle.files.is_empty());
    assert!(empty_bundle.exported_fns.is_empty());

    // 2. Populated 3-file bundle when `@place(compute)` is present
    let compute_hir = parse_and_lower(
        r#"
@pure
@place(compute)
fn accumulate_i64(a: int, b: int) to int {
    return a + b
}

@place(compute)
fn hash_chunk(chunk: str) to str {
    return crypto.hash_secure(chunk)
}
"#,
    );
    assert_eq!(
        collect_compute_fn_names(&compute_hir),
        vec!["accumulate_i64".to_string(), "hash_chunk".to_string()]
    );

    let bundle = emit_wasm_compute_artifacts(&compute_hir);
    assert_eq!(
        bundle.exported_fns,
        vec!["accumulate_i64".to_string(), "hash_chunk".to_string()]
    );
    assert!(bundle.files.contains_key("wasm-compute/Cargo.toml"));
    assert!(bundle.files.contains_key("wasm-compute/src/lib.rs"));
    assert!(bundle.files.contains_key("src/vox-wasm-compute.ts"));

    let cargo_toml = &bundle.files["wasm-compute/Cargo.toml"];
    assert!(cargo_toml.contains("crate-type = [\"cdylib\"]"));
    assert!(cargo_toml.contains("edition = \"2024\""));
    assert!(cargo_toml.contains("libm"));
    assert!(cargo_toml.contains("rust_decimal"));
    assert!(cargo_toml.contains("default-features = false"));
    assert!(cargo_toml.contains("vox-crypto"));

    let lib_rs = &bundle.files["wasm-compute/src/lib.rs"];
    assert!(lib_rs.contains("pub extern \"C\" fn accumulate_i64(a: i64, b: i64) -> i64"));
    assert!(lib_rs.contains("pub extern \"C\" fn hash_chunk("));

    let loader_ts = &bundle.files["src/vox-wasm-compute.ts"];
    assert!(loader_ts.contains("initVoxWasmCompute"));
    assert!(loader_ts.contains("isWasmComputeReady"));
    assert!(loader_ts.contains("BigInt64Array"));
    assert!(loader_ts.contains("Float64Array"));
    assert!(loader_ts.contains("TextEncoder"));
    assert!(loader_ts.contains("TextDecoder"));
}
