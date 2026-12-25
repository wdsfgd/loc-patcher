use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const I2_DEFAULT_PATH_ID: i64 = 27666;
const I2_HEADER_LEN: usize = 56;

fn resources_path(dir: &Path) -> PathBuf {
    dir.join("Cult Of The Lamb_Data").join("resources.assets")
}

fn backup_path(dir: &Path) -> PathBuf {
    dir.join("Cult Of The Lamb_Data")
        .join("resources.assets.bak")
}

fn read_u32_be(buf: &[u8], off: usize) -> u32 {
    u32::from_be_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_u64_be(buf: &[u8], off: usize) -> u64 {
    u64::from_be_bytes(buf[off..off + 8].try_into().unwrap())
}

fn write_u64_be(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_be_bytes());
}

fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i64_le(buf: &[u8], off: usize) -> i64 {
    i64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn write_u32_le(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn write_u64_le(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

fn align4(pos: usize) -> usize {
    (pos + 3) & !3
}

fn align8(pos: usize) -> usize {
    (pos + 7) & !7
}

fn read_unity_str<'a>(buf: &'a [u8], pos: &mut usize) -> Result<&'a str, String> {
    if *pos + 4 > buf.len() {
        return Err("Unexpected EOF reading string length".into());
    }
    let n = read_u32_le(buf, *pos) as usize;
    *pos += 4;
    if *pos + n > buf.len() {
        return Err("Unexpected EOF reading string bytes".into());
    }
    let s = std::str::from_utf8(&buf[*pos..*pos + n])
        .map_err(|e| format!("Invalid UTF-8 in I2Languages: {e}"))?;
    *pos = align4(*pos + n);
    Ok(s)
}

fn write_unity_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
    let pad = (4 - (b.len() & 3)) & 3;
    out.resize(out.len() + pad, 0);
}

fn patch_i2_raw(
    raw: &[u8],
    translations: &HashMap<String, String>,
) -> Result<(Vec<u8>, usize), String> {
    if raw.len() < I2_HEADER_LEN + 4 {
        return Err("I2Languages object too small".into());
    }
    let mut pos = I2_HEADER_LEN;
    let term_count = read_u32_le(raw, pos) as usize;
    pos += 4;

    let mut out = Vec::with_capacity(raw.len() + 65536);
    out.extend_from_slice(&raw[..I2_HEADER_LEN]);
    out.extend_from_slice(&(term_count as u32).to_le_bytes());

    let mut updated = 0usize;
    for _ in 0..term_count {
        let term = read_unity_str(raw, &mut pos)?;
        let term_type = read_i32_le(raw, pos);
        pos += 4;

        let lang_count = read_u32_le(raw, pos) as usize;
        pos += 4;
        let mut langs = Vec::with_capacity(lang_count);
        for _ in 0..lang_count {
            langs.push(read_unity_str(raw, &mut pos)?.to_string());
        }

        let flag_count = read_u32_le(raw, pos) as usize;
        pos += 4;
        if pos + flag_count > raw.len() {
            return Err("Unexpected EOF reading flags".into());
        }
        let flags = &raw[pos..pos + flag_count];
        pos = align4(pos + flag_count);

        let touch_count = read_u32_le(raw, pos) as usize;
        pos += 4;
        let mut touches = Vec::with_capacity(touch_count);
        for _ in 0..touch_count {
            touches.push(read_unity_str(raw, &mut pos)?);
        }

        if let Some(tr) = translations.get(term) {
            if langs.len() > 3 && !langs[3].trim().is_empty() && !term.starts_with("FONTS/") {
                langs[3] = tr.clone();
                updated += 1;
            }
        }

        write_unity_str(&mut out, term);
        out.extend_from_slice(&term_type.to_le_bytes());
        out.extend_from_slice(&(langs.len() as u32).to_le_bytes());
        for l in &langs {
            write_unity_str(&mut out, l);
        }
        out.extend_from_slice(&(flags.len() as u32).to_le_bytes());
        out.extend_from_slice(flags);
        let fpad = (4 - (flags.len() & 3)) & 3;
        out.resize(out.len() + fpad, 0);
        out.extend_from_slice(&(touches.len() as u32).to_le_bytes());
        for t in &touches {
            write_unity_str(&mut out, t);
        }
    }

    out.extend_from_slice(&raw[pos..]);
    Ok((out, updated))
}

struct ObjInfo {
    meta_offset: usize,
    path_id: i64,
    byte_start: u64,
    byte_size: u32,
}

fn parse_object_table(buf: &[u8]) -> Result<(u64, u64, Vec<ObjInfo>), String> {
    if buf.len() < 48 {
        return Err("resources.assets too small".into());
    }
    let version = read_u32_be(buf, 8);
    if version < 22 {
        return Err(format!("Unsupported SerializedFile version: {version}"));
    }
    let file_size = read_u64_be(buf, 24);
    let data_offset = read_u64_be(buf, 32);

    let mut pos = 48usize;
    let nul = buf[pos..]
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| "Missing unity_version terminator".to_string())?;
    pos += nul + 1;

    // target_platform (i32) + enable_type_tree (u8) + type_count (i32)
    let enable_tt = buf[pos + 4];
    if enable_tt != 0 {
        return Err("TypeTree enabled in resources.assets (unexpected)".into());
    }
    let type_count = read_i32_le(buf, pos + 5) as usize;
    pos += 9;

    for _ in 0..type_count {
        let class_id = read_i32_le(buf, pos);
        pos += 7; // class_id(4) + is_stripped(1) + script_type_index(2)
        if class_id == 114 {
            pos += 16; // script_id
        }
        pos += 16; // old_type_hash
    }

    let obj_count = read_i32_le(buf, pos) as usize;
    pos = align4(pos + 4);

    let mut objs = Vec::with_capacity(obj_count);
    for i in 0..obj_count {
        let off = pos + i * 24;
        if off + 24 > buf.len() {
            return Err("ObjectInfo table truncated".into());
        }
        objs.push(ObjInfo {
            meta_offset: off,
            path_id: read_i64_le(buf, off),
            byte_start: read_u64_le(buf, off + 8),
            byte_size: read_u32_le(buf, off + 16),
        });
    }

    Ok((file_size, data_offset, objs))
}

fn is_i2_languages(slice: &[u8]) -> bool {
    slice.len() >= 44 && &slice[28..43] == b"\x0b\x00\x00\x00I2Languages"
}

pub fn apply_patch(dir: &Path, json_bytes: &[u8]) -> Result<String, String> {
    let res_path = resources_path(dir);
    let bak_path = backup_path(dir);
    if !res_path.is_file() {
        return Err(format!("Missing {}", res_path.display()));
    }
    if !bak_path.is_file() {
        fs::copy(&res_path, &bak_path)
            .map_err(|e| format!("Failed to create backup {}: {e}", bak_path.display()))?;
    }

    let translations: HashMap<String, String> =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Invalid translation JSON: {e}"))?;

    let orig =
        fs::read(&bak_path).map_err(|e| format!("Failed to read {}: {e}", bak_path.display()))?;
    let (orig_file_size, data_offset, objs) = parse_object_table(&orig)?;

    let target_idx = objs
        .iter()
        .position(|o| {
            o.path_id == I2_DEFAULT_PATH_ID && {
                let s = (data_offset + o.byte_start) as usize;
                let e = s + o.byte_size as usize;
                e <= orig.len() && is_i2_languages(&orig[s..e])
            }
        })
        .or_else(|| {
            objs.iter().position(|o| {
                let s = (data_offset + o.byte_start) as usize;
                let e = s + o.byte_size as usize;
                e <= orig.len() && is_i2_languages(&orig[s..e])
            })
        })
        .ok_or_else(|| "I2Languages object not found in resources.assets".to_string())?;

    let target = &objs[target_idx];
    let abs_start = (data_offset + target.byte_start) as usize;
    let abs_end = abs_start + target.byte_size as usize;

    let (new_i2, updated) = patch_i2_raw(&orig[abs_start..abs_end], &translations)?;

    // Determine padded slot size of the original object so subsequent objects stay 8-byte aligned
    let next_start = objs
        .iter()
        .filter(|o| o.byte_start > target.byte_start)
        .map(|o| o.byte_start)
        .min();

    let old_slot_end = match next_start {
        Some(ns) => (data_offset + ns) as usize,
        None => orig.len(),
    };
    let old_slot_len = old_slot_end - abs_start;
    let new_slot_len = if next_start.is_some() {
        align8(new_i2.len())
    } else {
        new_i2.len()
    };
    let delta = new_slot_len as i64 - old_slot_len as i64;

    let mut out = Vec::with_capacity((orig.len() as i64 + delta) as usize);
    out.extend_from_slice(&orig[..abs_start]);
    out.extend_from_slice(&new_i2);
    out.resize(out.len() + (new_slot_len - new_i2.len()), 0);
    out.extend_from_slice(&orig[old_slot_end..]);

    // Update header file_size
    let new_file_size = (orig_file_size as i64 + delta) as u64;
    write_u64_be(&mut out, 24, new_file_size);

    // Update target byte_size and shift subsequent objects
    write_u32_le(&mut out, target.meta_offset + 16, new_i2.len() as u32);
    for o in &objs {
        if o.byte_start > target.byte_start {
            let shifted = (o.byte_start as i64 + delta) as u64;
            write_u64_le(&mut out, o.meta_offset + 8, shifted);
        }
    }

    let tmp_path = res_path.with_extension("assets.tmp");
    fs::write(&tmp_path, &out)
        .map_err(|e| format!("Failed to write {}: {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, &res_path)
        .map_err(|e| format!("Failed to replace {}: {e}", res_path.display()))?;

    Ok(format!(
        "Patched {updated} strings into Cult Of The Lamb_Data/resources.assets."
    ))
}

pub fn restore(dir: &Path) -> Result<bool, String> {
    let res_path = resources_path(dir);
    let bak_path = backup_path(dir);
    if !bak_path.is_file() {
        return Ok(false);
    }
    fs::copy(&bak_path, &res_path)
        .map_err(|e| format!("Failed to restore {}: {e}", res_path.display()))?;
    Ok(true)
}
