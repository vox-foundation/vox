use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Endian codecs & bitfield helpers across unsigned types (32 tasks)
    for (ty, bytes, sfx) in [
        ("u16", 2usize, "u16"),
        ("u32", 4, "u32"),
        ("u64", 8, "u64"),
        ("u128", 16, "u128"),
    ] {
        let fn_le = format!("decode_le_slice_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Decode `bytes: &[u8]` as a sequence of little-endian `{ty}` integers, returning `None` if `bytes.len() % {bytes} != 0`."),
            format!("pub fn {fn_le}(bytes: &[u8]) -> Option<Vec<{ty}>>"),
            format!("pub fn {fn_le}(bytes: &[u8]) -> Option<Vec<{ty}>> {{\n    if bytes.len() % {bytes} != 0 {{ return None; }}\n    Some(bytes.chunks_exact({bytes}).map(|c| {ty}::from_le_bytes(c.try_into().unwrap())).collect())\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let b = (42 as {ty}).to_le_bytes(); assert_eq!({fn_le}(&b), Some(vec![42])); assert_eq!({fn_le}(&[1]), None); }} }}"),
        ));
        seq += 1;

        let fn_be = format!("encode_be_slice_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Encode `vals: &[{ty}]` into a big-endian byte vector `Vec<u8>`."),
            format!("pub fn {fn_be}(vals: &[{ty}]) -> Vec<u8>"),
            format!("pub fn {fn_be}(vals: &[{ty}]) -> Vec<u8> {{\n    let mut out = Vec::with_capacity(vals.len() * {bytes});\n    for &v in vals {{ out.extend_from_slice(&v.to_be_bytes()); }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_be}(&[1]).len(), {bytes}); assert_eq!(*{fn_be}(&[1]).last().unwrap(), 1); }} }}"),
        ));
        seq += 1;

        let fn_par = format!("even_parity_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Return `true` iff `x: {ty}` has an even number of set (`1`) bits."),
            format!("pub fn {fn_par}(x: {ty}) -> bool"),
            format!("pub fn {fn_par}(x: {ty}) -> bool {{\n    x.count_ones() % 2 == 0\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert!({fn_par}(0)); assert!(!{fn_par}(1)); assert!({fn_par}(3)); }} }}"),
        ));
        seq += 1;

        let fn_ham = format!("hamming_distance_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Return the Hamming distance (number of differing bit positions) between `a: {ty}` and `b: {ty}`."),
            format!("pub fn {fn_ham}(a: {ty}, b: {ty}) -> u32"),
            format!("pub fn {fn_ham}(a: {ty}, b: {ty}) -> u32 {{\n    (a ^ b).count_ones()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_ham}(0b1010, 0b1100), 2); assert_eq!({fn_ham}(7, 7), 0); }} }}"),
        ));
        seq += 1;

        let fn_low = format!("clear_lowest_set_bit_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Clear the lowest set bit of `x: {ty}` (returning `0` if `x == 0`)."),
            format!("pub fn {fn_low}(x: {ty}) -> {ty}"),
            format!("pub fn {fn_low}(x: {ty}) -> {ty} {{\n    x & x.wrapping_sub(1)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_low}(0b1010), 0b1000); assert_eq!({fn_low}(0), 0); }} }}"),
        ));
        seq += 1;

        let fn_iso = format!("isolate_lowest_set_bit_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Isolate the lowest set bit of `x: {ty}` (`0` if `x == 0`)."),
            format!("pub fn {fn_iso}(x: {ty}) -> {ty}"),
            format!("pub fn {fn_iso}(x: {ty}) -> {ty} {{\n    x & x.wrapping_neg()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_iso}(0b10100), 0b100); assert_eq!({fn_iso}(0), 0); }} }}"),
        ));
        seq += 1;

        let fn_pow2 = format!("next_pow2_checked_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Return the smallest power of two `>= x` for `{ty}`, or `None` on overflow."),
            format!("pub fn {fn_pow2}(x: {ty}) -> Option<{ty}>"),
            format!("pub fn {fn_pow2}(x: {ty}) -> Option<{ty}> {{\n    x.checked_next_power_of_two()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pow2}(0), Some(1)); assert_eq!({fn_pow2}(5), Some(8)); assert_eq!({fn_pow2}({ty}::MAX), None); }} }}"),
        ));
        seq += 1;

        let fn_set = format!("set_bit_indices_{sfx}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Return the ascending 0-based bit indices where `x: {ty}` has a `1` bit."),
            format!("pub fn {fn_set}(mut x: {ty}) -> Vec<u32>"),
            format!("pub fn {fn_set}(mut x: {ty}) -> Vec<u32> {{\n    let mut out = Vec::new();\n    while x != 0 {{\n        out.push(x.trailing_zeros());\n        x &= x - 1;\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_set}(0b10101), vec![0, 2, 4]); assert!({fn_set}(0).is_empty()); }} }}"),
        ));
        seq += 1;
    }

    // 2. Varint, ZigZag, Hex, Checksums, Bitfields, Framing, & Gray Code (48 tasks: 24 curated + 24 bitfield/XOR/shift)
    let extras: &[(&str, &str, &str, &str)] = &[
        (
            "Encode `n: u64` using unsigned LEB128 varint encoding (7 payload bits per byte, MSB continuation bit).",
            "pub fn encode_uleb128(mut n: u64) -> Vec<u8>",
            "pub fn encode_uleb128(mut n: u64) -> Vec<u8> {\n    let mut out = Vec::new();\n    loop {\n        let mut b = (n & 0x7f) as u8;\n        n >>= 7;\n        if n != 0 { b |= 0x80; }\n        out.push(b);\n        if n == 0 { break; }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(encode_uleb128(0), vec![0]); assert_eq!(encode_uleb128(300), vec![0xac, 0x02]); } }",
        ),
        (
            "Decode one unsigned LEB128 varint from `bytes`, returning `Some((value, bytes_consumed))`, or `None` on truncation or `u64` overflow.",
            "pub fn decode_uleb128(bytes: &[u8]) -> Option<(u64, usize)>",
            "pub fn decode_uleb128(bytes: &[u8]) -> Option<(u64, usize)> {\n    let mut val = 0u64;\n    let mut shift = 0u32;\n    for (i, &b) in bytes.iter().enumerate() {\n        if shift >= 64 || (shift == 63 && (b & 0x7f) > 1) { return None; }\n        val |= ((b & 0x7f) as u64) << shift;\n        if b & 0x80 == 0 { return Some((val, i + 1)); }\n        shift += 7;\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(decode_uleb128(&[0xac, 0x02, 0xff]), Some((300, 2))); assert_eq!(decode_uleb128(&[0x80]), None); } }",
        ),
        (
            "Encode a signed `i64` into `u64` using Protobuf ZigZag encoding `(n << 1) ^ (n >> 63)`.",
            "pub fn zigzag_encode_i64(n: i64) -> u64",
            "pub fn zigzag_encode_i64(n: i64) -> u64 {\n    ((n << 1) ^ (n >> 63)) as u64\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(zigzag_encode_i64(0), 0); assert_eq!(zigzag_encode_i64(-1), 1); assert_eq!(zigzag_encode_i64(1), 2); assert_eq!(zigzag_encode_i64(-2), 3); } }",
        ),
        (
            "Decode a ZigZag-encoded `u64` back into signed `i64`.",
            "pub fn zigzag_decode_i64(u: u64) -> i64",
            "pub fn zigzag_decode_i64(u: u64) -> i64 {\n    ((u >> 1) as i64) ^ (-((u & 1) as i64))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(zigzag_decode_i64(0), 0); assert_eq!(zigzag_decode_i64(1), -1); assert_eq!(zigzag_decode_i64(2), 1); assert_eq!(zigzag_decode_i64(3), -2); } }",
        ),
        (
            "Compute the 64-bit FNV-1a hash of `data: &[u8]` (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`).",
            "pub fn fnv1a_64(data: &[u8]) -> u64",
            "pub fn fnv1a_64(data: &[u8]) -> u64 {\n    let mut h: u64 = 0xcbf2_9ce4_8422_2325;\n    for &b in data {\n        h ^= b as u64;\n        h = h.wrapping_mul(0x0000_0100_0000_01b3);\n    }\n    h\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(fnv1a_64(b\"\"), 0xcbf2_9ce4_8422_2325); assert_ne!(fnv1a_64(b\"vox\"), fnv1a_64(b\"rust\")); } }",
        ),
        (
            "Compute the Adler-32 checksum of `data: &[u8]` (`MOD_ADLER = 65521`).",
            "pub fn adler32_checksum(data: &[u8]) -> u32",
            "pub fn adler32_checksum(data: &[u8]) -> u32 {\n    const MOD: u32 = 65521;\n    let (mut a, mut b) = (1u32, 0u32);\n    for &byte in data {\n        a = (a + byte as u32) % MOD;\n        b = (b + a) % MOD;\n    }\n    (b << 16) | a\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(adler32_checksum(b\"Wikipedia\"), 0x11E60398); } }",
        ),
        (
            "Compute the standard IEEE 802.3 CRC-32 checksum of `data: &[u8]` (reflected polynomial `0xEDB88320`).",
            "pub fn crc32_ieee(data: &[u8]) -> u32",
            "pub fn crc32_ieee(data: &[u8]) -> u32 {\n    let mut crc = 0xFFFF_FFFFu32;\n    for &b in data {\n        crc ^= b as u32;\n        for _ in 0..8 {\n            let mask = (crc & 1).wrapping_neg();\n            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);\n        }\n    }\n    !crc\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(crc32_ieee(b\"123456789\"), 0xCBF43926); } }",
        ),
        (
            "Encode `data: &[u8]` as a lowercase hexadecimal `String`.",
            "pub fn encode_hex_lower(data: &[u8]) -> String",
            "pub fn encode_hex_lower(data: &[u8]) -> String {\n    const HEX: &[u8; 16] = b\"0123456789abcdef\";\n    let mut out = String::with_capacity(data.len() * 2);\n    for &b in data {\n        out.push(HEX[(b >> 4) as usize] as char);\n        out.push(HEX[(b & 0x0f) as usize] as char);\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(encode_hex_lower(&[0x00, 0xab, 0xff]), \"00abff\"); } }",
        ),
        (
            "Decode a hexadecimal string (case-insensitive, even length) into `Option<Vec<u8>>`.",
            "pub fn decode_hex_bytes(s: &str) -> Option<Vec<u8>>",
            "pub fn decode_hex_bytes(s: &str) -> Option<Vec<u8>> {\n    let b = s.as_bytes();\n    if b.len() % 2 != 0 { return None; }\n    let val = |c: u8| match c { b'0'..=b'9' => Some(c - b'0'), b'a'..=b'f' => Some(c - b'a' + 10), b'A'..=b'F' => Some(c - b'A' + 10), _ => None };\n    let mut out = Vec::with_capacity(b.len() / 2);\n    for pair in b.chunks_exact(2) { out.push((val(pair[0])? << 4) | val(pair[1])?); }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(decode_hex_bytes(\"00AbFf\"), Some(vec![0x00, 0xab, 0xff])); assert_eq!(decode_hex_bytes(\"abc\"), None); } }",
        ),
        (
            "Convert binary `n: u64` to its Gray code `n ^ (n >> 1)` and also implement inverse `gray_to_binary` inside `gray_roundtrip_check`? Instead, return `(n ^ (n >> 1))` directly.",
            "pub fn binary_to_gray(n: u64) -> u64",
            "pub fn binary_to_gray(n: u64) -> u64 {\n    n ^ (n >> 1)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(binary_to_gray(0), 0); assert_eq!(binary_to_gray(3), 2); assert_eq!(binary_to_gray(4), 6); } }",
        ),
        (
            "Convert a Gray code `g: u64` back to standard binary.",
            "pub fn gray_to_binary(mut g: u64) -> u64",
            "pub fn gray_to_binary(mut g: u64) -> u64 {\n    let mut mask = g >> 1;\n    while mask != 0 { g ^= mask; mask >>= 1; }\n    g\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { for n in 0..32u64 { assert_eq!(gray_to_binary(n ^ (n >> 1)), n); } } }",
        ),
        (
            "Pack `(r, g, b, a): (u8, u8, u8, u8)` into a single `u32` as `0xRRGGBBAA`.",
            "pub fn pack_rgba_u32(r: u8, g: u8, b: u8, a: u8) -> u32",
            "pub fn pack_rgba_u32(r: u8, g: u8, b: u8, a: u8) -> u32 {\n    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(pack_rgba_u32(0x12, 0x34, 0x56, 0x78), 0x12345678); } }",
        ),
        (
            "Unpack a `0xRRGGBBAA` `u32` into `(r, g, b, a)`.",
            "pub fn unpack_rgba_u32(px: u32) -> (u8, u8, u8, u8)",
            "pub fn unpack_rgba_u32(px: u32) -> (u8, u8, u8, u8) {\n    (((px >> 24) & 0xff) as u8, ((px >> 16) & 0xff) as u8, ((px >> 8) & 0xff) as u8, (px & 0xff) as u8)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unpack_rgba_u32(0x12345678), (0x12, 0x34, 0x56, 0x78)); } }",
        ),
        (
            "Parse length-prefixed frames from `buf: &[u8]` where each frame starts with a 2-byte big-endian `u16` length followed by that many payload bytes. Return `None` if truncated.",
            "pub fn parse_u16_frames<'a>(mut buf: &'a [u8]) -> Option<Vec<&'a [u8]>>",
            "pub fn parse_u16_frames<'a>(mut buf: &'a [u8]) -> Option<Vec<&'a [u8]>> {\n    let mut out = Vec::new();\n    while !buf.is_empty() {\n        if buf.len() < 2 { return None; }\n        let len = u16::from_be_bytes([buf[0], buf[1]]) as usize;\n        buf = &buf[2..];\n        if buf.len() < len { return None; }\n        out.push(&buf[..len]);\n        buf = &buf[len..];\n    }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(parse_u16_frames(&[0, 2, b'a', b'b', 0, 1, b'c']), Some(vec![&b\"ab\"[..], &b\"c\"[..]])); assert_eq!(parse_u16_frames(&[0, 3, b'a']), None); } }",
        ),
        (
            "Encode a slice of byte payloads into concatenated `[u16 big-endian length][payload]` frames, returning `None` if any payload exceeds `u16::MAX`.",
            "pub fn encode_u16_frames(frames: &[&[u8]]) -> Option<Vec<u8>>",
            "pub fn encode_u16_frames(frames: &[&[u8]]) -> Option<Vec<u8>> {\n    let mut out = Vec::new();\n    for &f in frames {\n        let len = u16::try_from(f.len()).ok()?;\n        out.extend_from_slice(&len.to_be_bytes());\n        out.extend_from_slice(f);\n    }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(encode_u16_frames(&[b\"hi\", b\"!\"]), Some(vec![0, 2, b'h', b'i', 0, 1, b'!'])); } }",
        ),
        (
            "Compute the XOR fold of all bytes in `data: &[u8]` (`0` if empty).",
            "pub fn xor_checksum_u8(data: &[u8]) -> u8",
            "pub fn xor_checksum_u8(data: &[u8]) -> u8 {\n    data.iter().fold(0u8, |acc, &b| acc ^ b)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(xor_checksum_u8(&[0xaa, 0x55]), 0xff); assert_eq!(xor_checksum_u8(&[]), 0); } }",
        ),
        (
            "Find the single unique `u64` in `xs` where every other number appears exactly twice (returns `0` if empty).",
            "pub fn single_number_xor(xs: &[u64]) -> u64",
            "pub fn single_number_xor(xs: &[u64]) -> u64 {\n    xs.iter().fold(0u64, |acc, &x| acc ^ x)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(single_number_xor(&[4, 1, 2, 1, 2]), 4); } }",
        ),
        (
            "Count total set bits across all bytes in `data: &[u8]`.",
            "pub fn total_popcount_bytes(data: &[u8]) -> usize",
            "pub fn total_popcount_bytes(data: &[u8]) -> usize {\n    data.iter().map(|b| b.count_ones() as usize).sum()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(total_popcount_bytes(&[0xff, 0x01, 0x00]), 9); } }",
        ),
        (
            "Extract a `width`-bit unsigned field starting at LSB offset `shift` from `word: u64`. Return `None` if `width == 0 || width > 64 || shift >= 64`.",
            "pub fn extract_bitfield(word: u64, shift: u32, width: u32) -> Option<u64>",
            "pub fn extract_bitfield(word: u64, shift: u32, width: u32) -> Option<u64> {\n    if width == 0 || width > 64 || shift >= 64 { return None; }\n    let mask = if width == 64 { u64::MAX } else { (1u64 << width) - 1 };\n    Some((word >> shift) & mask)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(extract_bitfield(0b1101_0110, 2, 4), Some(0b0101)); assert_eq!(extract_bitfield(1, 0, 0), None); } }",
        ),
        (
            "Reverse the bit order of each byte in `data: &[u8]` and return a new `Vec<u8>`.",
            "pub fn reverse_bits_bytes(data: &[u8]) -> Vec<u8>",
            "pub fn reverse_bits_bytes(data: &[u8]) -> Vec<u8> {\n    data.iter().map(|b| b.reverse_bits()).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(reverse_bits_bytes(&[0b1000_0001, 0b1100_0000]), vec![0b1000_0001, 0b0000_0011]); } }",
        ),
        (
            "Check whether `bits: &[u8]` represents a valid UTF-8 string and return its `char` count, or `None` if invalid UTF-8.",
            "pub fn utf8_char_count(bytes: &[u8]) -> Option<usize>",
            "pub fn utf8_char_count(bytes: &[u8]) -> Option<usize> {\n    std::str::from_utf8(bytes).ok().map(|s| s.chars().count())\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(utf8_char_count(\"héllo\".as_bytes()), Some(5)); assert_eq!(utf8_char_count(&[0xff, 0xfe]), None); } }",
        ),
        (
            "Split `data: &[u8]` into `Vec<u8>` where each output byte is the bitwise XOR of `data[i]` and `key[i % key.len()]` (return empty if `key` is empty).",
            "pub fn repeating_key_xor(data: &[u8], key: &[u8]) -> Vec<u8>",
            "pub fn repeating_key_xor(data: &[u8], key: &[u8]) -> Vec<u8> {\n    if key.is_empty() { return Vec::new(); }\n    data.iter().enumerate().map(|(i, &b)| b ^ key[i % key.len()]).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let enc = repeating_key_xor(b\"hello\", b\"k\"); assert_eq!(repeating_key_xor(&enc, b\"k\"), b\"hello\"); } }",
        ),
        (
            "Pack a slice of booleans into a byte vector (LSB-first within each byte, zero-padded on the final byte).",
            "pub fn pack_bools_lsb(bits: &[bool]) -> Vec<u8>",
            "pub fn pack_bools_lsb(bits: &[bool]) -> Vec<u8> {\n    let mut out = vec![0u8; bits.len().div_ceil(8)];\n    for (i, &b) in bits.iter().enumerate() {\n        if b { out[i / 8] |= 1u8 << (i % 8); }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(pack_bools_lsb(&[true, false, true, false, false, false, false, false, true]), vec![0b0000_0101, 0b0000_0001]); } }",
        ),
        (
            "Unpack `n_bits` booleans from an LSB-first packed byte slice `bytes`, returning `None` if `bytes.len() * 8 < n_bits`.",
            "pub fn unpack_bools_lsb(bytes: &[u8], n_bits: usize) -> Option<Vec<bool>>",
            "pub fn unpack_bools_lsb(bytes: &[u8], n_bits: usize) -> Option<Vec<bool>> {\n    if bytes.len().saturating_mul(8) < n_bits { return None; }\n    Some((0..n_bits).map(|i| (bytes[i / 8] >> (i % 8)) & 1 == 1).collect())\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(unpack_bools_lsb(&[0b0000_0101], 4), Some(vec![true, false, true, false])); assert_eq!(unpack_bools_lsb(&[], 1), None); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in extras {
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 24 rotate/mask/swap bit-manipulation tasks across shift amounts (to hit exact 80)
    for shift in [1u32, 3, 5, 7, 11, 13] {
        let fn_rl = format!("rotl_u32_by_{shift}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Rotate each `u32` in `xs` left by `{shift}` bits and return the resulting `Vec<u32>`."),
            format!("pub fn {fn_rl}(xs: &[u32]) -> Vec<u32>"),
            format!("pub fn {fn_rl}(xs: &[u32]) -> Vec<u32> {{\n    xs.iter().map(|&x| x.rotate_left({shift})).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_rl}(&[1]), vec![1u32 << {shift}]); }} }}"),
        ));
        seq += 1;

        let fn_rr = format!("rotr_u64_by_{shift}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Rotate each `u64` in `xs` right by `{shift}` bits and return the resulting `Vec<u64>`."),
            format!("pub fn {fn_rr}(xs: &[u64]) -> Vec<u64>"),
            format!("pub fn {fn_rr}(xs: &[u64]) -> Vec<u64> {{\n    xs.iter().map(|&x| x.rotate_right({shift})).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_rr}(&[1u64 << {shift}]), vec![1]); }} }}"),
        ));
        seq += 1;

        let fn_msk = format!("low_bits_mask_{shift}");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Keep only the lowest `{shift}` bits of each `u64` in `xs`."),
            format!("pub fn {fn_msk}(xs: &[u64]) -> Vec<u64>"),
            format!("pub fn {fn_msk}(xs: &[u64]) -> Vec<u64> {{\n    let mask = (1u64 << {shift}) - 1;\n    xs.iter().map(|&x| x & mask).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_msk}(&[u64::MAX]), vec![(1u64 << {shift}) - 1]); }} }}"),
        ));
        seq += 1;

        let fn_tog = format!("toggle_bit_{shift}_u64");
        out.push(cand(
            format!("rv113_bit_{seq:03}"),
            "v113_bits_bytes",
            format!("Toggle bit `{shift}` (0-based from LSB) on `x: u64`."),
            format!("pub fn {fn_tog}(x: u64) -> u64"),
            format!("pub fn {fn_tog}(x: u64) -> u64 {{\n    x ^ (1u64 << {shift})\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_tog}(0), 1u64 << {shift}); assert_eq!({fn_tog}(1u64 << {shift}), 0); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
