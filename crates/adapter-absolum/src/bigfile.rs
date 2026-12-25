use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const LOC_TYPE_UTF16LE: &[u8] = &[
    b'L', 0, b'o', 0, b'c', 0, b'a', 0, b'l', 0, b'i', 0, b'z', 0, b'a', 0, b't', 0, b'i', 0, b'o',
    0, b'n', 0, b'D', 0, b'a', 0, b't', 0, b'a', 0,
];

fn read_7bit_int(buf: &[u8], pos: &mut usize) -> Result<usize, String> {
    let mut val: usize = 0;
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() {
            return Err("Unexpected EOF while reading 7-bit int".into());
        }
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as usize) << shift;
        if b & 0x80 == 0 {
            return Ok(val);
        }
        shift += 7;
        if shift >= 35 {
            return Err("Invalid 7-bit int".into());
        }
    }
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut val: u64 = 0;
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() {
            return Err("Unexpected EOF while reading varint".into());
        }
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok(val);
        }
        shift += 7;
        if shift >= 64 {
            return Err("Invalid varint".into());
        }
    }
}

fn write_varint(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let mut b = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            b |= 0x80;
        }
        out.push(b);
        if val == 0 {
            break;
        }
    }
}

fn write_pb_bytes(out: &mut Vec<u8>, field_num: u64, data: &[u8]) {
    write_varint(out, (field_num << 3) | 2);
    write_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

fn patch_entry_pb(
    entry_buf: &[u8],
    translations: &HashMap<String, String>,
) -> Result<(Vec<u8>, bool), String> {
    let mut pos = 0usize;
    let mut key: Option<&[u8]> = None;
    let mut val: Option<&[u8]> = None;
    let mut other_fields: Vec<(u64, u64, Vec<u8>)> = Vec::new();

    while pos < entry_buf.len() {
        let tag = read_varint(entry_buf, &mut pos)?;
        let fn_num = tag >> 3;
        let wt = tag & 7;
        if wt == 2 {
            let ln = read_varint(entry_buf, &mut pos)? as usize;
            if pos + ln > entry_buf.len() {
                return Err("Protobuf entry truncated".into());
            }
            let slice = &entry_buf[pos..pos + ln];
            pos += ln;
            match fn_num {
                1 => key = Some(slice),
                2 => val = Some(slice),
                _ => other_fields.push((fn_num, wt, slice.to_vec())),
            }
        } else if wt == 0 {
            let v = read_varint(entry_buf, &mut pos)?;
            let mut tmp = Vec::new();
            write_varint(&mut tmp, v);
            other_fields.push((fn_num, wt, tmp));
        } else {
            return Err(format!("Unsupported protobuf wire type {wt} in entry"));
        }
    }

    let key_bytes = key.unwrap_or(&[]);
    let key_str = std::str::from_utf8(key_bytes).unwrap_or("");
    if let Some(new_val) = translations.get(key_str) {
        let mut out = Vec::with_capacity(key_bytes.len() + new_val.len() + 8);
        write_pb_bytes(&mut out, 1, key_bytes);
        write_pb_bytes(&mut out, 2, new_val.as_bytes());
        for (fnum, wt, data) in other_fields {
            if wt == 2 {
                write_pb_bytes(&mut out, fnum, &data);
            } else {
                write_varint(&mut out, (fnum << 3) | wt);
                out.extend_from_slice(&data);
            }
        }
        return Ok((out, true));
    }

    let _ = val;
    Ok((entry_buf.to_vec(), false))
}

fn patch_lang_block(
    lang_buf: &[u8],
    translations: &HashMap<String, String>,
) -> Result<(Vec<u8>, usize), String> {
    let mut pos = 0usize;
    let mut lang_code: Option<&[u8]> = None;
    let mut raw_fields: Vec<(u64, u64, &[u8])> = Vec::new();

    while pos < lang_buf.len() {
        let tag = read_varint(lang_buf, &mut pos)?;
        let fn_num = tag >> 3;
        let wt = tag & 7;
        if wt == 2 {
            let ln = read_varint(lang_buf, &mut pos)? as usize;
            if pos + ln > lang_buf.len() {
                return Err("Protobuf lang block truncated".into());
            }
            let slice = &lang_buf[pos..pos + ln];
            pos += ln;
            if fn_num == 1 {
                lang_code = Some(slice);
            }
            raw_fields.push((fn_num, wt, slice));
        } else if wt == 0 {
            let start = pos;
            let _ = read_varint(lang_buf, &mut pos)?;
            raw_fields.push((fn_num, wt, &lang_buf[start..pos]));
        } else {
            return Err(format!("Unsupported protobuf wire type {wt} in lang block"));
        }
    }

    if lang_code != Some(b"en") {
        return Ok((lang_buf.to_vec(), 0));
    }

    let mut out = Vec::with_capacity(lang_buf.len() + 65536);
    let mut replaced = 0usize;
    for (fn_num, wt, slice) in raw_fields {
        if wt == 2 && fn_num == 2 {
            let (new_entry, hit) = patch_entry_pb(slice, translations)?;
            if hit {
                replaced += 1;
            }
            write_pb_bytes(&mut out, 2, &new_entry);
        } else if wt == 2 {
            write_pb_bytes(&mut out, fn_num, slice);
        } else {
            write_varint(&mut out, (fn_num << 3) | wt);
            out.extend_from_slice(slice);
        }
    }
    Ok((out, replaced))
}

fn patch_localization_pb(
    pb_buf: &[u8],
    translations: &HashMap<String, String>,
) -> Result<(Vec<u8>, usize), String> {
    let mut pos = 0usize;
    let mut out = Vec::with_capacity(pb_buf.len() + 65536);
    let mut total_replaced = 0usize;

    while pos < pb_buf.len() {
        let tag = read_varint(pb_buf, &mut pos)?;
        let fn_num = tag >> 3;
        let wt = tag & 7;
        if wt == 2 {
            let ln = read_varint(pb_buf, &mut pos)? as usize;
            if pos + ln > pb_buf.len() {
                return Err("LocalizationData protobuf truncated".into());
            }
            let slice = &pb_buf[pos..pos + ln];
            pos += ln;
            if fn_num == 1 {
                let (patched_lang, cnt) = patch_lang_block(slice, translations)?;
                total_replaced += cnt;
                write_pb_bytes(&mut out, 1, &patched_lang);
            } else {
                write_pb_bytes(&mut out, fn_num, slice);
            }
        } else if wt == 0 {
            let start = pos;
            let _ = read_varint(pb_buf, &mut pos)?;
            write_varint(&mut out, tag);
            out.extend_from_slice(&pb_buf[start..pos]);
        } else {
            return Err(format!("Unsupported protobuf wire type {wt} in root"));
        }
    }

    Ok((out, total_replaced))
}

pub fn bigfile_paths(game_dir: &Path) -> (PathBuf, PathBuf) {
    let data_dir = game_dir.join("data");
    (data_dir.join("bigfile"), data_dir.join("bigfile.bak"))
}

pub fn apply_patch(game_dir: &Path, json_bytes: &[u8]) -> Result<String, String> {
    let translations: HashMap<String, String> =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Invalid translation JSON: {e}"))?;

    let (bigfile_path, backup_path) = bigfile_paths(game_dir);
    if !bigfile_path.is_file() {
        return Err(format!("{} not found", bigfile_path.display()));
    }

    // Create backup once if it doesn't exist yet
    if !backup_path.is_file() {
        fs::copy(&bigfile_path, &backup_path)
            .map_err(|e| format!("Failed to create backup {}: {e}", backup_path.display()))?;
    }

    // Always read from the clean backup so repeated edits/patches stay clean
    let compressed = fs::read(&backup_path)
        .map_err(|e| format!("Failed to read {}: {e}", backup_path.display()))?;
    let mut decoder = DeflateDecoder::new(&compressed[..]);
    let mut dec = Vec::new();
    decoder
        .read_to_end(&mut dec)
        .map_err(|e| format!("Failed to decompress bigfile: {e}"))?;

    if dec.len() < 4 {
        return Err("Decompressed bigfile too small".into());
    }
    let count = u32::from_le_bytes(dec[0..4].try_into().unwrap()) as usize;
    let mut pos = 4usize;

    let mut out_dec = Vec::with_capacity(dec.len() + 65536);
    out_dec.extend_from_slice(&dec[0..4]);

    let mut found_loc = false;
    let mut replaced_count = 0usize;

    for _ in 0..count {
        let entry_header_start = pos;
        let l1 = read_7bit_int(&dec, &mut pos)?;
        if pos + l1 > dec.len() {
            return Err("bigfile truncated at type_name".into());
        }
        let type_bytes = &dec[pos..pos + l1];
        pos += l1;

        let l2 = read_7bit_int(&dec, &mut pos)?;
        if pos + l2 + 4 > dec.len() {
            return Err("bigfile truncated at asset_name".into());
        }
        pos += l2;

        let sz = u32::from_le_bytes(dec[pos..pos + 4].try_into().unwrap()) as usize;
        let sz_pos = pos;
        pos += 4;
        if pos + sz > dec.len() {
            return Err("bigfile truncated at payload".into());
        }
        let payload = &dec[pos..pos + sz];
        pos += sz;

        if type_bytes == LOC_TYPE_UTF16LE {
            found_loc = true;
            let (patched_pb, cnt) = patch_localization_pb(payload, &translations)?;
            replaced_count = cnt;
            out_dec.extend_from_slice(&dec[entry_header_start..sz_pos]);
            out_dec.extend_from_slice(&(patched_pb.len() as u32).to_le_bytes());
            out_dec.extend_from_slice(&patched_pb);
        } else {
            out_dec.extend_from_slice(&dec[entry_header_start..pos]);
        }
    }

    if !found_loc {
        return Err("LocalizationData entry not found in bigfile".into());
    }

    let tmp_path = bigfile_path.with_extension("tmp");
    {
        let file =
            fs::File::create(&tmp_path).map_err(|e| format!("Failed to create temp file: {e}"))?;
        let mut encoder = DeflateEncoder::new(file, Compression::default());
        encoder
            .write_all(&out_dec)
            .map_err(|e| format!("Failed to compress bigfile: {e}"))?;
        encoder
            .finish()
            .map_err(|e| format!("Failed to finalize compressed bigfile: {e}"))?;
    }

    fs::rename(&tmp_path, &bigfile_path).map_err(|e| format!("Failed to replace bigfile: {e}"))?;

    Ok(format!(
        "Updated {replaced_count} / {} keys in data/bigfile.",
        translations.len()
    ))
}

pub fn restore(game_dir: &Path) -> Result<bool, String> {
    let (bigfile_path, backup_path) = bigfile_paths(game_dir);
    if !backup_path.is_file() {
        return Ok(false);
    }
    fs::copy(&backup_path, &bigfile_path).map_err(|e| format!("Failed to restore backup: {e}"))?;
    Ok(true)
}
