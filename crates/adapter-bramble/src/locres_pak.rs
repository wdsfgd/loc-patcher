use std::collections::HashMap;
use std::path::{Path, PathBuf};

const LOCRES_MAGIC: [u8; 16] = [
    0x0e, 0x14, 0x74, 0x75, 0x67, 0x4a, 0x03, 0xfc, 0x4a, 0x15, 0x90, 0x9d, 0xc3, 0x37, 0x7f, 0x1b,
];
const PAK_MAGIC: u32 = 0x5a6f_12e1;
const PAK_VERSION_V11: u32 = 11;
const MOUNT_POINT: &str = "../../../";
const LOCRES_REL_IN_PAK: &str = "Bramble_TMK/Content/Localization/Game/en/Game.locres";
const MOD_PAK_FILENAME: &str = "Bramble_TMK-WindowsNoEditor_99_Indonesian_P.pak";

/// Structural UE4 LocRes v3 manifest (namespace/key hashes only, no game text).
static LOCRES_MANIFEST_JSON: &[u8] = include_bytes!("../data/locres_manifest.json");

fn write_fstring(out: &mut Vec<u8>, s: &str, force_utf16: bool) {
    if s.is_empty() {
        out.extend_from_slice(&0i32.to_le_bytes());
        return;
    }
    if !force_utf16 && s.is_ascii() {
        let bytes = s.as_bytes();
        out.extend_from_slice(&((bytes.len() + 1) as i32).to_le_bytes());
        out.extend_from_slice(bytes);
        out.push(0);
    } else {
        let u16s: Vec<u16> = s.encode_utf16().collect();
        let char_count = u16s.len() + 1;
        out.extend_from_slice(&(-(char_count as i32)).to_le_bytes());
        for c in u16s {
            out.extend_from_slice(&c.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
}

struct KeySpec {
    key_hash: u32,
    key: String,
    key_utf16: bool,
    src_hash: u32,
}

struct NamespaceSpec {
    ns_hash: u32,
    ns: String,
    ns_utf16: bool,
    keys: Vec<KeySpec>,
}

struct Manifest {
    version: u8,
    namespaces: Vec<NamespaceSpec>,
}

fn parse_manifest() -> Result<Manifest, String> {
    let val: serde_json::Value = serde_json::from_slice(LOCRES_MANIFEST_JSON)
        .map_err(|e| format!("Invalid embedded locres manifest: {e}"))?;
    let version = val
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or("Manifest missing 'version'")? as u8;
    let ns_arr = val
        .get("namespaces")
        .and_then(|v| v.as_array())
        .ok_or("Manifest missing 'namespaces'")?;

    let mut namespaces = Vec::with_capacity(ns_arr.len());
    for ns_val in ns_arr {
        let ns_hash = ns_val["ns_hash"].as_u64().ok_or("Missing ns_hash")? as u32;
        let ns = ns_val["ns"].as_str().ok_or("Missing ns")?.to_string();
        let ns_utf16 = ns_val["ns_utf16"].as_bool().unwrap_or(false);
        let keys_arr = ns_val["keys"].as_array().ok_or("Missing keys")?;
        let mut keys = Vec::with_capacity(keys_arr.len());
        for k_val in keys_arr {
            keys.push(KeySpec {
                key_hash: k_val["key_hash"].as_u64().ok_or("Missing key_hash")? as u32,
                key: k_val["key"].as_str().ok_or("Missing key")?.to_string(),
                key_utf16: k_val["key_utf16"].as_bool().unwrap_or(false),
                src_hash: k_val["src_hash"].as_u64().ok_or("Missing src_hash")? as u32,
            });
        }
        namespaces.push(NamespaceSpec {
            ns_hash,
            ns,
            ns_utf16,
            keys,
        });
    }
    Ok(Manifest {
        version,
        namespaces,
    })
}

/// Accepts `{ "id": "target" }`, `[{ "id": ..., "target": ... }]`, or `{ "entries": [...] }`.
fn parse_translations(json_bytes: &[u8]) -> Result<HashMap<String, String>, String> {
    let val: serde_json::Value =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Invalid JSON: {e}"))?;

    if let Some(obj) = val.as_object() {
        if let Some(arr) = obj.get("entries").and_then(|v| v.as_array()) {
            return parse_entry_array(arr);
        }
        let mut map = HashMap::with_capacity(obj.len());
        for (k, v) in obj {
            let target = v
                .as_str()
                .ok_or_else(|| format!("Value for key '{k}' must be a string"))?;
            map.insert(k.clone(), target.to_string());
        }
        return Ok(map);
    }

    if let Some(arr) = val.as_array() {
        return parse_entry_array(arr);
    }

    Err("JSON must be an object {\"id\": \"target\"} or an array of {id, target} objects".into())
}

fn parse_entry_array(arr: &[serde_json::Value]) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::with_capacity(arr.len());
    for item in arr {
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or("Missing string field 'id'")?;
        let target = item
            .get("target")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("Missing string field 'target' for {id}"))?;
        map.insert(id.to_string(), target.to_string());
    }
    Ok(map)
}

fn rebuild_locres(tr_map: &HashMap<String, String>) -> Result<(Vec<u8>, usize, usize), String> {
    let manifest = parse_manifest()?;
    let mut total_entries = 0usize;
    let mut replaced = 0usize;

    let mut new_strings: Vec<(String, i32)> = Vec::new();
    let mut str_to_idx: HashMap<String, i32> = HashMap::new();
    let mut ns_indices: Vec<Vec<i32>> = Vec::with_capacity(manifest.namespaces.len());

    for ns in &manifest.namespaces {
        let mut idxs = Vec::with_capacity(ns.keys.len());
        for k in &ns.keys {
            let eid = format!(
                "{}::{}",
                if ns.ns.is_empty() { "DEFAULT" } else { &ns.ns },
                k.key
            );
            let final_text = match tr_map.get(&eid) {
                Some(t) => {
                    replaced += 1;
                    t.clone()
                }
                None => k.key.clone(),
            };
            let new_idx = if let Some(&idx) = str_to_idx.get(&final_text) {
                new_strings[idx as usize].1 += 1;
                idx
            } else {
                let idx = new_strings.len() as i32;
                str_to_idx.insert(final_text.clone(), idx);
                new_strings.push((final_text, 1));
                idx
            };
            idxs.push(new_idx);
            total_entries += 1;
        }
        ns_indices.push(idxs);
    }

    let mut ns_buf = Vec::new();
    ns_buf.extend_from_slice(&(total_entries as u32).to_le_bytes());
    ns_buf.extend_from_slice(&(manifest.namespaces.len() as u32).to_le_bytes());
    for (ns, idxs) in manifest.namespaces.iter().zip(ns_indices.iter()) {
        ns_buf.extend_from_slice(&ns.ns_hash.to_le_bytes());
        write_fstring(&mut ns_buf, &ns.ns, ns.ns_utf16);
        ns_buf.extend_from_slice(&(ns.keys.len() as u32).to_le_bytes());
        for (k, &str_idx) in ns.keys.iter().zip(idxs.iter()) {
            ns_buf.extend_from_slice(&k.key_hash.to_le_bytes());
            write_fstring(&mut ns_buf, &k.key, k.key_utf16);
            ns_buf.extend_from_slice(&k.src_hash.to_le_bytes());
            ns_buf.extend_from_slice(&str_idx.to_le_bytes());
        }
    }

    let mut str_buf = Vec::new();
    str_buf.extend_from_slice(&(new_strings.len() as u32).to_le_bytes());
    for (text, ref_cnt) in &new_strings {
        write_fstring(&mut str_buf, text, false);
        str_buf.extend_from_slice(&ref_cnt.to_le_bytes());
    }

    let new_str_offset = (16 + 1 + 8 + ns_buf.len()) as i64;
    let mut out = Vec::with_capacity(25 + ns_buf.len() + str_buf.len());
    out.extend_from_slice(&LOCRES_MAGIC);
    out.push(manifest.version);
    out.extend_from_slice(&new_str_offset.to_le_bytes());
    out.extend_from_slice(&ns_buf);
    out.extend_from_slice(&str_buf);

    Ok((out, replaced, total_entries))
}

/// Minimal RFC 3174 SHA-1 (zero external dependency).
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xefcd_ab89;
    let mut h2: u32 = 0x98ba_dcfe;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xc3d2_e1f0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdcu32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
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

/// FNV-1a 64-bit hash used by UE4 Pak PathHashIndex (`Fnv64BugFix`).
fn fnv64_path_hash(path_lower_utf16le: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in path_lower_utf16le {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn pak_write_fstring(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&((bytes.len() + 1) as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
}

/// Builds an unencrypted, uncompressed UE4 V11 (`Fnv64BugFix`) `.pak` containing `Game.locres`.
pub fn build_single_file_pak_v11(locres_bytes: &[u8]) -> Vec<u8> {
    let data_sha1 = sha1(locres_bytes);
    let file_size = locres_bytes.len() as u64;

    let mut pak = Vec::with_capacity(locres_bytes.len() + 1024);

    // 1. Record header (offset=0 relative to record, uncompressed, method=0, flags=0, block_size=0)
    pak.extend_from_slice(&0u64.to_le_bytes());
    pak.extend_from_slice(&file_size.to_le_bytes());
    pak.extend_from_slice(&file_size.to_le_bytes());
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(&data_sha1);
    pak.push(0);
    pak.extend_from_slice(&0u32.to_le_bytes());
    pak.extend_from_slice(locres_bytes);

    // Encoded pak entry (flags=0xe000_0000: offset_32bit | size_32bit | uncompressed_32bit)
    let mut encoded_entry = Vec::with_capacity(12);
    encoded_entry.extend_from_slice(&0xe000_0000u32.to_le_bytes());
    encoded_entry.extend_from_slice(&0u32.to_le_bytes());
    encoded_entry.extend_from_slice(&(file_size as u32).to_le_bytes());

    // PathHashIndex (1 entry)
    let lower = LOCRES_REL_IN_PAK.to_ascii_lowercase();
    let mut utf16le = Vec::with_capacity(lower.len() * 2);
    for c in lower.encode_utf16() {
        utf16le.extend_from_slice(&c.to_le_bytes());
    }
    let path_hash = fnv64_path_hash(&utf16le);

    let mut phi_buf = Vec::with_capacity(20);
    phi_buf.extend_from_slice(&1u32.to_le_bytes());
    phi_buf.extend_from_slice(&path_hash.to_le_bytes());
    phi_buf.extend_from_slice(&0i32.to_le_bytes());
    phi_buf.extend_from_slice(&0u32.to_le_bytes());
    let phi_sha1 = sha1(&phi_buf);

    // FullDirectoryIndex
    let mut fdi_buf = Vec::new();
    let rel_dir = "Bramble_TMK/Content/Localization/Game/en/";
    let file_name = "Game.locres";
    let dir_chain = [
        "/",
        "Bramble_TMK/",
        "Bramble_TMK/Content/",
        "Bramble_TMK/Content/Localization/",
        "Bramble_TMK/Content/Localization/Game/",
        rel_dir,
    ];
    fdi_buf.extend_from_slice(&(dir_chain.len() as u32).to_le_bytes());
    for d in dir_chain {
        pak_write_fstring(&mut fdi_buf, d);
        if d == rel_dir {
            fdi_buf.extend_from_slice(&1u32.to_le_bytes());
            pak_write_fstring(&mut fdi_buf, file_name);
            fdi_buf.extend_from_slice(&0i32.to_le_bytes());
        } else {
            fdi_buf.extend_from_slice(&0u32.to_le_bytes());
        }
    }
    let fdi_sha1 = sha1(&fdi_buf);

    // Primary index
    let primary_offset = pak.len() as u64;
    let mut primary_prefix = Vec::new();
    pak_write_fstring(&mut primary_prefix, MOUNT_POINT);
    primary_prefix.extend_from_slice(&1u32.to_le_bytes());
    primary_prefix.extend_from_slice(&0u64.to_le_bytes());

    let primary_size =
        (primary_prefix.len() + 4 + 8 + 8 + 20 + 4 + 8 + 8 + 20 + 4 + encoded_entry.len() + 4)
            as u64;
    let phi_offset = primary_offset + primary_size;
    let phi_size = phi_buf.len() as u64;
    let fdi_offset = phi_offset + phi_size;
    let fdi_size = fdi_buf.len() as u64;

    let mut primary = primary_prefix;
    primary.extend_from_slice(&1u32.to_le_bytes());
    primary.extend_from_slice(&phi_offset.to_le_bytes());
    primary.extend_from_slice(&phi_size.to_le_bytes());
    primary.extend_from_slice(&phi_sha1);
    primary.extend_from_slice(&1u32.to_le_bytes());
    primary.extend_from_slice(&fdi_offset.to_le_bytes());
    primary.extend_from_slice(&fdi_size.to_le_bytes());
    primary.extend_from_slice(&fdi_sha1);
    primary.extend_from_slice(&(encoded_entry.len() as u32).to_le_bytes());
    primary.extend_from_slice(&encoded_entry);
    primary.extend_from_slice(&0u32.to_le_bytes()); // trailing unencoded files count
    debug_assert_eq!(primary.len() as u64, primary_size);

    let primary_sha1 = sha1(&primary);
    pak.extend_from_slice(&primary);
    pak.extend_from_slice(&phi_buf);
    pak.extend_from_slice(&fdi_buf);

    // Footer (UE4 V11)
    pak.extend_from_slice(&[0u8; 16]); // encryption key guid
    pak.push(0); // encrypted index = false
    pak.extend_from_slice(&PAK_MAGIC.to_le_bytes());
    pak.extend_from_slice(&PAK_VERSION_V11.to_le_bytes());
    pak.extend_from_slice(&primary_offset.to_le_bytes());
    pak.extend_from_slice(&primary_size.to_le_bytes());
    pak.extend_from_slice(&primary_sha1);
    pak.extend_from_slice(&[0u8; 160]); // compression methods (all None)

    pak
}

// Unique 24-byte pattern in Bramble_TMK-Win64-Shipping.exe (FPakPlatformFile bSigned check).
// Original: cmp byte [rcx+0x248], 0; mov rsi,r8; mov rdi,rdx; mov rbx,rcx; jne +0x34 (75 34)
// Patched : replace jne +0x34 with NOP NOP (90 90) so unsigned _P.pak mounts cleanly.
const SIG_PREFIX: [u8; 16] = [
    0x80, 0xb9, 0x48, 0x02, 0x00, 0x00, 0x00, 0x49, 0x8b, 0xf0, 0x48, 0x8b, 0xfa, 0x48, 0x8b, 0xd9,
];
const SIG_ORIG_JMP: [u8; 2] = [0x75, 0x34];
const SIG_PATCH_NOP: [u8; 2] = [0x90, 0x90];
const SIG_SUFFIX: [u8; 6] = [0xe8, 0x85, 0xb7, 0x9d, 0xfe, 0x48];

fn game_root(game_dir: &Path) -> PathBuf {
    let direct = game_dir.join("Bramble_TMK");
    if direct.is_dir() {
        return game_dir.to_path_buf();
    }
    game_dir
        .join("IntermediateBuildDRM")
        .join("WindowsNoEditor")
}

pub fn paks_dir(game_dir: &Path) -> PathBuf {
    game_root(game_dir)
        .join("Bramble_TMK")
        .join("Content")
        .join("Paks")
}

pub fn shipping_exe_path(game_dir: &Path) -> PathBuf {
    game_root(game_dir)
        .join("Bramble_TMK")
        .join("Binaries")
        .join("Win64")
        .join("Bramble_TMK-Win64-Shipping.exe")
}

pub fn mod_pak_path(game_dir: &Path) -> PathBuf {
    paks_dir(game_dir).join(MOD_PAK_FILENAME)
}

pub fn is_valid_game_dir(dir: &Path) -> bool {
    paks_dir(dir)
        .join("Bramble_TMK-WindowsNoEditor.pak")
        .is_file()
        && shipping_exe_path(dir).is_file()
}

fn find_pattern(haystack: &[u8], mid: &[u8; 2]) -> Option<usize> {
    let mut pat = Vec::with_capacity(SIG_PREFIX.len() + 2 + SIG_SUFFIX.len());
    pat.extend_from_slice(&SIG_PREFIX);
    pat.extend_from_slice(mid);
    pat.extend_from_slice(&SIG_SUFFIX);
    haystack
        .windows(pat.len())
        .position(|w| w == pat.as_slice())
        .map(|pos| pos + SIG_PREFIX.len())
}

fn ensure_sig_bypass(game_dir: &Path) -> Result<bool, String> {
    let exe_path = shipping_exe_path(game_dir);
    let bak_path = exe_path.with_extension("exe.bak");
    let mut data = std::fs::read(&exe_path)
        .map_err(|e| format!("Failed to read {}: {e}", exe_path.display()))?;

    if find_pattern(&data, &SIG_PATCH_NOP).is_some() {
        return Ok(false);
    }
    let off = find_pattern(&data, &SIG_ORIG_JMP).ok_or_else(|| {
        "Pak signature check pattern not found in Bramble_TMK-Win64-Shipping.exe.".to_string()
    })?;

    if !bak_path.is_file() {
        std::fs::copy(&exe_path, &bak_path)
            .map_err(|e| format!("Failed to create backup {}: {e}", bak_path.display()))?;
    }
    data[off] = SIG_PATCH_NOP[0];
    data[off + 1] = SIG_PATCH_NOP[1];
    std::fs::write(&exe_path, &data)
        .map_err(|e| format!("Failed to patch {}: {e}", exe_path.display()))?;
    Ok(true)
}

pub fn apply_patch(game_dir: &Path, json_bytes: &[u8]) -> Result<String, String> {
    if !is_valid_game_dir(game_dir) {
        return Err("Bramble_TMK-WindowsNoEditor.pak or Shipping.exe not found.".into());
    }
    let tr_map = parse_translations(json_bytes)?;
    let (locres, replaced, total) = rebuild_locres(&tr_map)?;
    let pak_bytes = build_single_file_pak_v11(&locres);

    let patched_exe = ensure_sig_bypass(game_dir)?;

    let target = mod_pak_path(game_dir);
    std::fs::write(&target, &pak_bytes).map_err(|e| format!("Failed to write patch pak: {e}"))?;

    // Clean up legacy ~mods/ placement if present.
    let legacy = paks_dir(game_dir).join("~mods").join(MOD_PAK_FILENAME);
    if legacy.is_file() {
        let _ = std::fs::remove_file(&legacy);
        if let Some(mods_dir) = legacy.parent() {
            let _ = std::fs::remove_dir(mods_dir);
        }
    }

    let sig_note = if patched_exe {
        " (sig bypass applied, .exe.bak created)"
    } else {
        " (sig bypass already active)"
    };
    Ok(format!(
        "Installed {replaced}/{total} strings into {} ({} bytes){sig_note}.",
        target.display(),
        pak_bytes.len()
    ))
}

pub fn restore(game_dir: &Path) -> Result<bool, String> {
    let mut restored_any = false;

    let target = mod_pak_path(game_dir);
    if target.is_file() {
        std::fs::remove_file(&target).map_err(|e| format!("Failed to remove patch pak: {e}"))?;
        restored_any = true;
    }

    let legacy = paks_dir(game_dir).join("~mods").join(MOD_PAK_FILENAME);
    if legacy.is_file() {
        let _ = std::fs::remove_file(&legacy);
        if let Some(mods_dir) = legacy.parent() {
            let _ = std::fs::remove_dir(mods_dir);
        }
        restored_any = true;
    }

    let exe_path = shipping_exe_path(game_dir);
    let bak_path = exe_path.with_extension("exe.bak");
    if bak_path.is_file() {
        std::fs::copy(&bak_path, &exe_path)
            .map_err(|e| format!("Failed to restore {}: {e}", exe_path.display()))?;
        std::fs::remove_file(&bak_path)
            .map_err(|e| format!("Failed to remove backup {}: {e}", bak_path.display()))?;
        restored_any = true;
    }

    Ok(restored_any)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_rfc3174_abc() {
        let digest = sha1(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn fnv64_matches_ue4_bugfix_golden() {
        let lower = LOCRES_REL_IN_PAK.to_ascii_lowercase();
        let mut utf16le = Vec::with_capacity(lower.len() * 2);
        for c in lower.encode_utf16() {
            utf16le.extend_from_slice(&c.to_le_bytes());
        }
        assert_eq!(fnv64_path_hash(&utf16le), 0x0026_1bdf_36b9_5cdb);
    }

    #[test]
    fn rebuild_embedded_translation_and_pak_v11() {
        let raw = patcher_core::decode_embedded_json(include_bytes!("../data/id.json.deflate"))
            .expect("decode embedded id.json.deflate");
        let map = parse_translations(&raw).expect("parse map");
        assert_eq!(map.len(), 306);

        let (locres, replaced, total) = rebuild_locres(&map).expect("rebuild locres");
        assert_eq!(total, 306);
        assert_eq!(replaced, 306);
        assert_eq!(&locres[..16], &LOCRES_MAGIC);
        assert_eq!(locres[16], 3);

        let pak = build_single_file_pak_v11(&locres);
        // Footer magic sits 204 bytes from EOF in UE4 V11.
        let magic_off = pak.len() - 204;
        assert_eq!(
            u32::from_le_bytes(pak[magic_off..magic_off + 4].try_into().unwrap()),
            PAK_MAGIC
        );
        assert_eq!(
            u32::from_le_bytes(pak[magic_off + 4..magic_off + 8].try_into().unwrap()),
            PAK_VERSION_V11
        );
    }

    #[test]
    fn parse_translations_accepts_dict_and_legacy_array() {
        let dict = parse_translations(br#"{"DEFAULT::Back":"Kembali"}"#).unwrap();
        assert_eq!(
            dict.get("DEFAULT::Back").map(String::as_str),
            Some("Kembali")
        );

        let arr = parse_translations(br#"[{"id":"DEFAULT::Back","target":"Kembali"}]"#).unwrap();
        assert_eq!(
            arr.get("DEFAULT::Back").map(String::as_str),
            Some("Kembali")
        );
    }
}
