use std::collections::HashMap;
use std::fs;
use std::path::Path;

const KIT_HEADER_SIZE: usize = 37;
const KIT_ENTRY_SIZE: usize = 56;
const TARGET_ENTRY_IDX: usize = 0x0A3A;
const FLAG_COMPRESSED: u32 = 8;

/// Decompress Coldwood's chunked LZ4 block stream (4-byte LE chunk size prefix,
/// 64 KiB sliding dictionary carried across blocks).
fn decompress_lz4_chunked(src: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(expected_len);
    let mut pos = 0usize;

    while pos < src.len() && out.len() < expected_len {
        if pos + 4 > src.len() {
            return Err("Truncated LZ4 chunk length header".into());
        }
        let chunk_len = u32::from_le_bytes(src[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + chunk_len > src.len() {
            return Err("Truncated LZ4 chunk payload".into());
        }
        let chunk = &src[pos..pos + chunk_len];
        pos += chunk_len;

        decompress_lz4_block(chunk, &mut out)?;
    }

    if out.len() != expected_len {
        return Err(format!(
            "LZ4 decompressed size mismatch: got {}, expected {}",
            out.len(),
            expected_len
        ));
    }
    Ok(out)
}

fn decompress_lz4_block(src: &[u8], dst: &mut Vec<u8>) -> Result<(), String> {
    let mut ip = 0usize;
    while ip < src.len() {
        let token = src[ip] as usize;
        ip += 1;

        let mut lit_len = token >> 4;
        if lit_len == 15 {
            loop {
                if ip >= src.len() {
                    return Err("Unexpected EOF reading LZ4 literal length".into());
                }
                let s = src[ip] as usize;
                ip += 1;
                lit_len += s;
                if s != 255 {
                    break;
                }
            }
        }

        if ip + lit_len > src.len() {
            return Err("Unexpected EOF reading LZ4 literals".into());
        }
        dst.extend_from_slice(&src[ip..ip + lit_len]);
        ip += lit_len;

        if ip >= src.len() {
            break;
        }

        if ip + 2 > src.len() {
            return Err("Unexpected EOF reading LZ4 match offset".into());
        }
        let offset = (src[ip] as usize) | ((src[ip + 1] as usize) << 8);
        ip += 2;
        if offset == 0 || offset > dst.len() {
            return Err(format!(
                "Invalid LZ4 match offset: {offset} (dst len {})",
                dst.len()
            ));
        }

        let mut match_len = (token & 0x0F) + 4;
        if (token & 0x0F) == 15 {
            loop {
                if ip >= src.len() {
                    return Err("Unexpected EOF reading LZ4 match length".into());
                }
                let s = src[ip] as usize;
                ip += 1;
                match_len += s;
                if s != 255 {
                    break;
                }
            }
        }

        let start = dst.len() - offset;
        for i in 0..match_len {
            let b = dst[start + i];
            dst.push(b);
        }
    }
    Ok(())
}

/// Minimal pure-Rust SHA-1 (FIPS 180-4) so we keep zero extra crate dependencies.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for block in msg.chunks_exact(64) {
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes(word.try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(buf[off..off + 2].try_into().unwrap())
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn parse_translation_map(json_bytes: &[u8]) -> Result<HashMap<String, String>, String> {
    let val: serde_json::Value =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Invalid translation JSON: {e}"))?;
    let mut map = HashMap::new();
    match val {
        serde_json::Value::Object(obj) => {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    map.insert(k, s.to_string());
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let (Some(id), Some(target)) = (
                    item.get("id").and_then(|v| v.as_str()),
                    item.get("target").and_then(|v| v.as_str()),
                ) {
                    map.insert(id.to_string(), target.to_string());
                }
            }
        }
        _ => return Err("Translation JSON must be an object or array of {id, target}.".into()),
    }
    Ok(map)
}

pub fn apply_patch(game_dir: &Path, json_bytes: &[u8]) -> Result<String, String> {
    let translations = parse_translation_map(json_bytes)?;
    if translations.is_empty() {
        return Err("Translation JSON contains no entries.".into());
    }

    let kits_dir = game_dir.join("D3D11kits");
    let kit_path = kits_dir.join("Data.kit");
    let pak0_path = kits_dir.join("Data.kit.0");
    if !kit_path.is_file() || !pak0_path.is_file() {
        return Err("D3D11kits/Data.kit or Data.kit.0 not found.".into());
    }

    let backup_dir = game_dir.join("backup").join("D3D11kits");
    let bak_kit = backup_dir.join("Data.kit");
    let bak_pak0 = backup_dir.join("Data.kit.0");
    if !bak_kit.exists() || !bak_pak0.exists() {
        fs::create_dir_all(&backup_dir).map_err(|e| format!("Failed to create backup dir: {e}"))?;
        if !bak_kit.exists() {
            fs::copy(&kit_path, &bak_kit).map_err(|e| format!("Failed to backup Data.kit: {e}"))?;
        }
        if !bak_pak0.exists() {
            fs::copy(&pak0_path, &bak_pak0)
                .map_err(|e| format!("Failed to backup Data.kit.0: {e}"))?;
        }
    }

    // Always patch cleanly from the untouched backup copies.
    let mut kit = fs::read(&bak_kit).map_err(|e| format!("Failed to read backup Data.kit: {e}"))?;
    let mut pak0 =
        fs::read(&bak_pak0).map_err(|e| format!("Failed to read backup Data.kit.0: {e}"))?;

    if kit.len() < KIT_HEADER_SIZE || &kit[0..4] != b"kit!" {
        return Err("Invalid Data.kit magic (expected kit!).".into());
    }
    let info_off = read_u64_le(&kit, 16) as usize;
    let files = read_u32_le(&kit, 24) as usize;
    if TARGET_ENTRY_IDX >= files {
        return Err("Target localization entry index out of range.".into());
    }

    let entry_off = KIT_HEADER_SIZE
        .checked_add(info_off)
        .and_then(|s| s.checked_add(TARGET_ENTRY_IDX * KIT_ENTRY_SIZE))
        .ok_or_else(|| "Data.kit table offset overflow.".to_string())?;
    if entry_off + KIT_ENTRY_SIZE > kit.len() {
        return Err("Data.kit entry offset out of bounds.".into());
    }

    let flags = read_u32_le(&kit, entry_off);
    let pak_num = read_u16_le(&kit, entry_off + 4);
    let old_off = read_u32_le(&kit, entry_off + 6) as usize;
    let old_zsize = read_u64_le(&kit, entry_off + 12) as usize;
    let old_size = read_u64_le(&kit, entry_off + 20) as usize;
    let old_hash: [u8; 20] = kit[entry_off + 28..entry_off + 48].try_into().unwrap();

    if pak_num != 0 {
        return Err(format!(
            "Expected entry 0x{TARGET_ENTRY_IDX:04x} in Data.kit.0, got .{pak_num}"
        ));
    }
    if old_off + old_zsize > pak0.len() {
        return Err("Localization payload offset out of bounds in Data.kit.0.".into());
    }

    let raw_slice = &pak0[old_off..old_off + old_zsize];
    let orig_v0 = if (flags & FLAG_COMPRESSED) != 0 {
        decompress_lz4_chunked(raw_slice, old_size)?
    } else {
        raw_slice.to_vec()
    };

    let got_hash = sha1(&orig_v0);
    if got_hash != old_hash {
        return Err("SHA-1 mismatch on decompressed original 00000a3a.v0_.".into());
    }

    let text = std::str::from_utf8(&orig_v0)
        .map_err(|e| format!("Original 00000a3a.v0_ is not valid UTF-8: {e}"))?;
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = body.split("\r\n").collect();
    if lines.len() < 3 || lines[0] != "v0.01" {
        return Err("Unexpected header in 00000a3a.v0_ (expected v0.01).".into());
    }

    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len());
    out_lines.push("v0.01".into());
    let mut replaced = 0usize;
    let mut i = 1usize;
    while i + 1 < lines.len() {
        let key = lines[i];
        let orig_val = lines[i + 1];
        if let Some(t) = translations.get(key) {
            if t.contains('\r') || t.contains('\n') {
                return Err(format!("Raw newline found in translation for key {key}"));
            }
            out_lines.push(key.to_string());
            out_lines.push(t.clone());
            replaced += 1;
        } else {
            out_lines.push(key.to_string());
            out_lines.push(orig_val.to_string());
        }
        i += 2;
    }
    out_lines.push(String::new());

    let mut new_v0 = Vec::with_capacity(orig_v0.len() + 8192);
    new_v0.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    new_v0.extend_from_slice(out_lines.join("\r\n").as_bytes());

    let append_off = pak0.len();
    if append_off > u32::MAX as usize {
        return Err("Data.kit.0 offset exceeds 32-bit limit.".into());
    }
    pak0.extend_from_slice(&new_v0);

    let new_size = new_v0.len() as u64;
    let new_flags = flags & !FLAG_COMPRESSED;
    let new_hash = sha1(&new_v0);

    kit[entry_off..entry_off + 4].copy_from_slice(&new_flags.to_le_bytes());
    kit[entry_off + 4..entry_off + 6].copy_from_slice(&0u16.to_le_bytes());
    kit[entry_off + 6..entry_off + 10].copy_from_slice(&(append_off as u32).to_le_bytes());
    kit[entry_off + 10..entry_off + 12].copy_from_slice(&0u16.to_le_bytes());
    kit[entry_off + 12..entry_off + 20].copy_from_slice(&new_size.to_le_bytes());
    kit[entry_off + 20..entry_off + 28].copy_from_slice(&new_size.to_le_bytes());
    kit[entry_off + 28..entry_off + 48].copy_from_slice(&new_hash);

    fs::write(&pak0_path, &pak0).map_err(|e| format!("Failed to write Data.kit.0: {e}"))?;
    fs::write(&kit_path, &kit).map_err(|e| format!("Failed to write Data.kit: {e}"))?;

    Ok(format!(
        "Patched {replaced} strings into D3D11kits/Data.kit ({} bytes).",
        new_v0.len()
    ))
}

pub fn restore(game_dir: &Path) -> Result<bool, String> {
    let kits_dir = game_dir.join("D3D11kits");
    let backup_dir = game_dir.join("backup").join("D3D11kits");
    let bak_kit = backup_dir.join("Data.kit");
    let bak_pak0 = backup_dir.join("Data.kit.0");

    if !bak_kit.is_file() || !bak_pak0.is_file() {
        return Ok(false);
    }

    fs::copy(&bak_kit, kits_dir.join("Data.kit"))
        .map_err(|e| format!("Failed to restore Data.kit: {e}"))?;
    fs::copy(&bak_pak0, kits_dir.join("Data.kit.0"))
        .map_err(|e| format!("Failed to restore Data.kit.0: {e}"))?;
    Ok(true)
}
