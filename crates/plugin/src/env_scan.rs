//! One-time environment, system-spec and installed-mod scanner for `.drvp` troubleshooting
//! captures (`debug.telemetry_dump`).
//!
//! Privacy boundaries:
//! - Only inspects fixed relative locations strictly inside `<game_dir>` and skips symlinks.
//! - Never emits drive letters, full paths, machine names, usernames, or hardware serials.
//! - Never reads user config, save, log, or Lua files (`init.lua`, `config.json`, `user.ini`):
//!   versions come strictly from Windows PE version resources (`.exe`/`.dll`/`.asi`) and
//!   bounded (`<= 16 KiB`) `manifest.json` / `info.json` / `version.txt` metadata files.

use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;

use dryverpunk_core::directinput::{DeviceInfo, list_devices};
use dryverpunk_core::telemetry_export::{
    EnvironmentInfo, GpuInfo, ModEntry, ModsInventory, SystemInfo,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::core::{PCWSTR, s, w};

use crate::paths;

/// Cap on `.archive` filenames stored in the JSON header (`archives_total` records the true count).
const MAX_ARCHIVES: usize = 500;
/// Cap on manifest / version file size read from disk.
const MAX_MANIFEST_BYTES: u64 = 16 * 1024;

static CACHED: OnceLock<EnvironmentInfo> = OnceLock::new();
static DEVICES: OnceLock<Vec<DeviceInfo>> = OnceLock::new();

/// Scan the environment and list the attached game controllers on a background thread, so
/// the first drive's dump header doesn't wait on disk and DirectInput on the game thread.
/// Call once from `on_load`.
pub fn warm() {
    let _ = std::thread::Builder::new()
        .name("dryverpunk-env-scan".into())
        .spawn(|| {
            DEVICES.get_or_init(|| list_devices().unwrap_or_default());
            snapshot();
        });
}

/// The game controllers attached when the plugin loaded ([`warm`]); empty until that's done.
/// The wheel, pedals and lever in use are reported live elsewhere in the dump header.
pub fn devices() -> &'static [DeviceInfo] {
    DEVICES.get().map_or(&[], Vec::as_slice)
}

/// Cached once per session: executable version, zero-PII computer specs, and installed mods.
/// Normally filled by [`warm`]; a call before that finishes waits for it.
pub fn snapshot() -> EnvironmentInfo {
    CACHED
        .get_or_init(|| {
            let exe = std::env::current_exe().unwrap_or_default();
            let game_dir = paths::game_dir();
            scan(&exe, &game_dir)
        })
        .clone()
}

fn scan(exe_path: &Path, game_dir: &Path) -> EnvironmentInfo {
    let exe_name = exe_path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("unknown")
        .to_string();
    let (exe_file_version, exe_product_version) = read_pe_version(exe_path);
    EnvironmentInfo {
        exe_name,
        exe_file_version,
        exe_product_version,
        system: scan_system(),
        mods: scan_mods(game_dir),
    }
}

fn scan_system() -> SystemInfo {
    SystemInfo {
        os: os_version(),
        cpu: cpu_brand(),
        logical_cores: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(0),
        ram_mb: total_ram_mb(),
        gpus: scan_gpus(),
    }
}

/// True Windows OS version/build via `ntdll!RtlGetVersion` (unaffected by manifest shims).
fn os_version() -> String {
    #[repr(C)]
    struct Osversioninfoexw {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd_version: [u16; 128],
        sp_major: u16,
        sp_minor: u16,
        suite_mask: u16,
        product_type: u8,
        reserved: u8,
    }

    let Ok(ntdll) = (unsafe { GetModuleHandleW(w!("ntdll.dll")) }) else {
        return "Windows".into();
    };
    let Some(proc) = (unsafe { GetProcAddress(ntdll, s!("RtlGetVersion")) }) else {
        return "Windows".into();
    };
    let rtl_get_version: unsafe extern "system" fn(*mut Osversioninfoexw) -> i32 =
        unsafe { std::mem::transmute(proc) };
    let mut info = Osversioninfoexw {
        size: std::mem::size_of::<Osversioninfoexw>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform_id: 0,
        csd_version: [0; 128],
        sp_major: 0,
        sp_minor: 0,
        suite_mask: 0,
        product_type: 0,
        reserved: 0,
    };
    if unsafe { rtl_get_version(&mut info) } != 0 {
        return "Windows".into();
    }
    let label = if info.major == 10 && info.build >= 22000 {
        "Windows 11"
    } else if info.major == 10 {
        "Windows 10"
    } else {
        "Windows"
    };
    format!("{label} ({}.{}.{})", info.major, info.minor, info.build)
}

/// CPU brand string via x86_64 `cpuid` extended leaves `0x80000002..=0x80000004`.
fn cpu_brand() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        let max_ext = __cpuid(0x8000_0000).eax;
        if max_ext < 0x8000_0004 {
            return "unknown".into();
        }
        let mut bytes = [0u8; 48];
        for (i, leaf) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004]
            .into_iter()
            .enumerate()
        {
            let res = __cpuid(leaf);
            let base = i * 16;
            bytes[base..base + 4].copy_from_slice(&res.eax.to_le_bytes());
            bytes[base + 4..base + 8].copy_from_slice(&res.ebx.to_le_bytes());
            bytes[base + 8..base + 12].copy_from_slice(&res.ecx.to_le_bytes());
            bytes[base + 12..base + 16].copy_from_slice(&res.edx.to_le_bytes());
        }
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let raw = String::from_utf8_lossy(&bytes[..end]);
        let trimmed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            "unknown".into()
        } else {
            trimmed
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        "unknown".into()
    }
}

fn total_ram_mb() -> u64 {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        mem.ullTotalPhys / (1024 * 1024)
    } else {
        0
    }
}

fn scan_gpus() -> Vec<GpuInfo> {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut gpus = Vec::new();
    for idx in 0u32..16 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(idx) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let end = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..end])
            .trim()
            .to_string();
        gpus.push(GpuInfo {
            name,
            vram_mb: (desc.DedicatedVideoMemory as u64) / (1024 * 1024),
            vendor_id: desc.VendorId,
            device_id: desc.DeviceId,
        });
    }
    gpus
}

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// A PE binary's version resource, if it has one.
fn version_info(path: &Path) -> Option<Vec<u8>> {
    let wide = to_wide_null(path.as_os_str());
    let mut handle = 0u32;
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut handle)) };
    if size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    unsafe {
        GetFileVersionInfoW(
            PCWSTR(wide.as_ptr()),
            Some(0),
            size,
            buf.as_mut_ptr().cast(),
        )
    }
    .ok()?;
    Some(buf)
}

/// The numeric file version (`VS_FIXEDFILEINFO`) in a version resource, as `a.b.c.d`.
fn fixed_version(buf: &[u8]) -> Option<String> {
    let mut fixed_ptr = std::ptr::null_mut();
    let mut fixed_len = 0u32;
    let found = unsafe {
        VerQueryValueW(
            buf.as_ptr().cast(),
            w!("\\"),
            &mut fixed_ptr,
            &mut fixed_len,
        )
    }
    .as_bool();
    if !found
        || fixed_ptr.is_null()
        || (fixed_len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
    {
        return None;
    }
    let info = unsafe { &*(fixed_ptr as *const VS_FIXEDFILEINFO) };
    Some(format!(
        "{}.{}.{}.{}",
        info.dwFileVersionMS >> 16,
        info.dwFileVersionMS & 0xFFFF,
        info.dwFileVersionLS >> 16,
        info.dwFileVersionLS & 0xFFFF
    ))
}

/// The numeric file version of a PE binary (`a.b.c.d`). The game's string FileVersion is
/// something else (`3.0.5832351` on exe 3.0.88.65183), so the game build check uses this.
pub(crate) fn read_pe_fixed_version(path: &Path) -> Option<String> {
    fixed_version(&version_info(path)?)
}

/// Read `(FileVersion, ProductVersion)` from a Windows PE binary's version resource. The
/// string FileVersion wins over the numeric one when both are there.
pub(crate) fn read_pe_version(path: &Path) -> (Option<String>, Option<String>) {
    let Some(buf) = version_info(path) else {
        return (None, None);
    };
    let fixed_ver = fixed_version(&buf);

    // Determine translation language/codepage table for StringFileInfo lookups.
    let mut translations: Vec<(u16, u16)> = Vec::new();
    let mut trans_ptr = std::ptr::null_mut();
    let mut trans_len = 0u32;
    if unsafe {
        VerQueryValueW(
            buf.as_ptr().cast(),
            w!("\\VarFileInfo\\Translation"),
            &mut trans_ptr,
            &mut trans_len,
        )
    }
    .as_bool()
        && !trans_ptr.is_null()
        && trans_len >= 4
    {
        let count = (trans_len as usize) / 4;
        let pairs = unsafe { std::slice::from_raw_parts(trans_ptr as *const [u16; 2], count) };
        for &[lang, cp] in pairs {
            translations.push((lang, cp));
        }
    }
    if !translations.contains(&(0x0409, 0x04B0)) {
        translations.push((0x0409, 0x04B0));
    }

    let query_str = |key: &str| -> Option<String> {
        for &(lang, cp) in &translations {
            let sub = format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\{key}\0");
            let sub_w: Vec<u16> = sub.encode_utf16().collect();
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            if unsafe {
                VerQueryValueW(
                    buf.as_ptr().cast(),
                    PCWSTR(sub_w.as_ptr()),
                    &mut ptr,
                    &mut len,
                )
            }
            .as_bool()
                && !ptr.is_null()
                && len > 0
            {
                let slice = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
                let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let text = String::from_utf16_lossy(&slice[..end]).trim().to_string();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
        None
    };

    let product_ver = query_str("ProductVersion");
    let file_ver = query_str("FileVersion").or(fixed_ver);
    (file_ver, product_ver)
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn is_real_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}

fn read_small_text(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// The string value of the top-level `"key": "value"` in a small JSON manifest, without a JSON
/// parser crate. Keys inside nested objects or arrays (an author's or a dependency's `name`)
/// are skipped; a non-string or blank value gives `None`.
fn extract_json_string(text: &str, key: &str) -> Option<String> {
    let mut chars = text.chars().peekable();
    let mut depth = 0usize;
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '"' => {
                let token = read_json_string(&mut chars);
                if depth != 1 {
                    continue;
                }
                while chars.next_if(|c| c.is_whitespace()).is_some() {}
                if chars.next_if_eq(&':').is_none() || token != key {
                    continue; // a value, or another key (its value is scanned next)
                }
                while chars.next_if(|c| c.is_whitespace()).is_some() {}
                chars.next_if_eq(&'"')?;
                let value = read_json_string(&mut chars);
                let trimmed = value.trim();
                return (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            _ => {}
        }
    }
    None
}

/// The rest of a JSON string after its opening quote, through the closing quote. Escapes keep
/// the escaped character (`\"` gives `"`, `\n` gives `n`), enough for names and versions.
fn read_json_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => break,
            '\\' => {
                if let Some(esc) = chars.next() {
                    out.push(esc);
                }
            }
            c => out.push(c),
        }
    }
    out
}

fn pe_best_version(path: &Path) -> Option<String> {
    let (file_v, prod_v) = read_pe_version(path);
    prod_v.or(file_v)
}

fn scan_mods(game_dir: &Path) -> ModsInventory {
    let mut inv = ModsInventory::default();

    // 1. RED4ext loader + plugins (depth <= 2)
    let red4ext_dll = game_dir.join("red4ext/RED4ext.dll");
    if is_real_file(&red4ext_dll) {
        inv.red4ext.push(ModEntry {
            name: "RED4ext".into(),
            version: pe_best_version(&red4ext_dll),
            path: Some("RED4ext.dll".into()),
        });
    }
    let plugins_dir = game_dir.join("red4ext/plugins");
    if is_real_dir(&plugins_dir)
        && let Ok(entries) = fs::read_dir(&plugins_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_real_file(&p) && has_ext(&p, "dll") {
                inv.red4ext.push(ModEntry {
                    name: stem(&p),
                    version: pe_best_version(&p),
                    path: Some(name),
                });
            } else if is_real_dir(&p)
                && let Ok(sub) = fs::read_dir(&p)
            {
                for sub_entry in sub.flatten() {
                    let sp = sub_entry.path();
                    if is_real_file(&sp) && has_ext(&sp, "dll") {
                        let sub_name = sub_entry.file_name().to_string_lossy().into_owned();
                        inv.red4ext.push(ModEntry {
                            name: name.clone(),
                            version: pe_best_version(&sp),
                            path: Some(format!("{name}/{sub_name}")),
                        });
                    }
                }
            }
        }
    }
    inv.red4ext.sort_by_key(|a| a.name.to_lowercase());

    // 2. ASI plugins (CET, etc.)
    let asi_dir = game_dir.join("bin/x64/plugins");
    if is_real_dir(&asi_dir)
        && let Ok(entries) = fs::read_dir(&asi_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if is_real_file(&p) && has_ext(&p, "asi") {
                let fname = entry.file_name().to_string_lossy().into_owned();
                inv.asi.push(ModEntry {
                    name: stem(&p),
                    version: pe_best_version(&p),
                    path: Some(fname),
                });
            }
        }
    }
    inv.asi.sort_by_key(|a| a.name.to_lowercase());

    // 3. CET Lua mods (requires init.lua existence so Vortex-disabled leftover folders are
    // skipped; never reads init.lua or config.json contents).
    let cet_dir = game_dir.join("bin/x64/plugins/cyber_engine_tweaks/mods");
    if is_real_dir(&cet_dir)
        && let Ok(entries) = fs::read_dir(&cet_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if !is_real_dir(&p) || !is_real_file(&p.join("init.lua")) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = probe_cet_version(&p);
            inv.cet.push(ModEntry {
                name,
                version,
                path: None,
            });
        }
    }
    inv.cet.sort_by_key(|a| a.name.to_lowercase());

    // 4. Redscript top-level entries containing at least one `.reds` file
    inv.redscript = list_active_top_level(&game_dir.join("r6/scripts"), &["reds"]);

    // 5. TweakXL top-level entries containing at least one `.yaml`/`.yml`/`.tweak` file
    inv.tweaks = list_active_top_level(&game_dir.join("r6/tweaks"), &["yaml", "yml", "tweak"]);

    // 6. REDmod mods/*/info.json (only folders with an actual info.json)
    let redmod_dir = game_dir.join("mods");
    if is_real_dir(&redmod_dir)
        && let Ok(entries) = fs::read_dir(&redmod_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if !is_real_dir(&p) || !is_real_file(&p.join("info.json")) {
                continue;
            }
            let folder = entry.file_name().to_string_lossy().into_owned();
            let info_text = read_small_text(&p.join("info.json"));
            let name = info_text
                .as_deref()
                .and_then(|t| extract_json_string(t, "name"))
                .unwrap_or_else(|| folder.clone());
            let version = info_text
                .as_deref()
                .and_then(|t| extract_json_string(t, "version"));
            inv.redmod.push(ModEntry {
                name,
                version,
                path: Some(folder),
            });
        }
    }
    inv.redmod.sort_by_key(|a| a.name.to_lowercase());

    // 7. Archive mods (filenames only)
    let archive_dir = game_dir.join("archive/pc/mod");
    if is_real_dir(&archive_dir)
        && let Ok(entries) = fs::read_dir(&archive_dir)
    {
        let mut all: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (is_real_file(&p) && has_ext(&p, "archive"))
                    .then(|| e.file_name().to_string_lossy().into_owned())
            })
            .collect();
        all.sort_by_key(|a| a.to_lowercase());
        inv.archives_total = all.len();
        all.truncate(MAX_ARCHIVES);
        inv.archives = all;
    }

    inv
}

fn probe_cet_version(mod_dir: &Path) -> Option<String> {
    for file in ["manifest.json", "info.json"] {
        if let Some(text) = read_small_text(&mod_dir.join(file))
            && let Some(ver) = extract_json_string(&text, "version")
        {
            return Some(ver);
        }
    }
    if let Some(text) = read_small_text(&mod_dir.join("version.txt")) {
        let line = text.lines().next().unwrap_or("").trim();
        if !line.is_empty() && line.len() <= 64 {
            return Some(line.to_string());
        }
    }
    None
}

fn has_any_ext(path: &Path, exts: &[&str]) -> bool {
    exts.iter().any(|ext| has_ext(path, ext))
}

fn dir_contains_ext(dir: &Path, exts: &[&str], depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if is_real_file(&p) && has_any_ext(&p, exts) {
            return true;
        }
        if is_real_dir(&p) && dir_contains_ext(&p, exts, depth - 1) {
            return true;
        }
    }
    false
}

/// Top-level entries under `dir` that actually contain loadable files matching `exts`, so
/// empty/config-only leftover folders from disabled Vortex mods are ignored.
fn list_active_top_level(dir: &Path, exts: &[&str]) -> Vec<String> {
    if !is_real_dir(dir) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let active = (is_real_file(&p) && has_any_ext(&p, exts))
                || (is_real_dir(&p) && dir_contains_ext(&p, exts, 4));
            active.then(|| e.file_name().to_string_lossy().into_owned())
        })
        .collect();
    out.sort_by_key(|a| a.to_lowercase());
    out
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("unknown")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_version_has_four_numbers() {
        let kernel32 = Path::new(r"C:\Windows\System32\kernel32.dll");
        let v = read_pe_fixed_version(kernel32).expect("kernel32 has a version resource");
        let parts: Vec<&str> = v.split('.').collect();
        assert_eq!(parts.len(), 4, "{v}");
        assert!(parts.iter().all(|p| p.parse::<u16>().is_ok()), "{v}");
    }

    #[test]
    fn json_string_takes_only_top_level_keys() {
        let manifest = r#"{
            "author": {"name": "Someone", "version": "9"},
            "dependencies": [{"name": "Codeware", "version": "1.0"}],
            "description": "has \"name\": \"fake\" inside",
            "name": "  My Mod ",
            "version": "2.3.4"
        }"#;
        assert_eq!(
            extract_json_string(manifest, "name").as_deref(),
            Some("My Mod")
        );
        assert_eq!(
            extract_json_string(manifest, "version").as_deref(),
            Some("2.3.4")
        );
        assert_eq!(extract_json_string(manifest, "missing"), None);
        assert_eq!(extract_json_string(r#"{"version": 3}"#, "version"), None);
        assert_eq!(extract_json_string(r#"{"name": " "}"#, "name"), None);
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dryverpunk_envscan_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_mods_and_system_specs_without_reading_config_files() {
        let root = temp_dir("mods");
        fs::create_dir_all(root.join("red4ext/plugins/Codeware")).unwrap();
        fs::write(root.join("red4ext/plugins/Codeware/Codeware.dll"), b"").unwrap();
        // Disabled RED4ext plugin: leftover folder with no DLL -> must be skipped.
        fs::create_dir_all(root.join("red4ext/plugins/DisabledPlugin")).unwrap();
        fs::write(root.join("red4ext/plugins/DisabledPlugin/user.ini"), b"").unwrap();

        fs::create_dir_all(root.join("bin/x64/plugins/cyber_engine_tweaks/mods/my_mod")).unwrap();
        fs::write(
            root.join("bin/x64/plugins/cyber_engine_tweaks/mods/my_mod/init.lua"),
            b"",
        )
        .unwrap();
        fs::write(
            root.join("bin/x64/plugins/cyber_engine_tweaks/mods/my_mod/manifest.json"),
            r#"{"name": "My Mod", "version": "1.2.3"}"#,
        )
        .unwrap();
        fs::create_dir_all(root.join("bin/x64/plugins/cyber_engine_tweaks/mods/config_only"))
            .unwrap();
        fs::write(
            root.join("bin/x64/plugins/cyber_engine_tweaks/mods/config_only/init.lua"),
            b"",
        )
        .unwrap();
        fs::write(
            root.join("bin/x64/plugins/cyber_engine_tweaks/mods/config_only/config.json"),
            r#"{"version": "should-not-be-read"}"#,
        )
        .unwrap();
        // Vortex-disabled CET mod: init.lua removed, leftover config.json -> must be skipped.
        fs::create_dir_all(root.join("bin/x64/plugins/cyber_engine_tweaks/mods/vortex_disabled"))
            .unwrap();
        fs::write(
            root.join("bin/x64/plugins/cyber_engine_tweaks/mods/vortex_disabled/config.json"),
            r#"{"enabled": true}"#,
        )
        .unwrap();

        fs::create_dir_all(root.join("r6/scripts/dryverpunk")).unwrap();
        fs::write(root.join("r6/scripts/dryverpunk/hud.reds"), b"").unwrap();
        // Disabled redscript folder with no .reds -> must be skipped.
        fs::create_dir_all(root.join("r6/scripts/empty_disabled")).unwrap();

        fs::create_dir_all(root.join("r6/tweaks")).unwrap();
        fs::write(root.join("r6/tweaks/handling.yaml"), b"").unwrap();
        fs::create_dir_all(root.join("r6/tweaks/empty_tweak_dir")).unwrap();

        fs::create_dir_all(root.join("mods/custom_cars")).unwrap();
        fs::write(
            root.join("mods/custom_cars/info.json"),
            r#"{"name": "Custom Cars", "version": "2.0"}"#,
        )
        .unwrap();
        fs::create_dir_all(root.join("mods/disabled_redmod")).unwrap();

        fs::create_dir_all(root.join("archive/pc/mod")).unwrap();
        fs::write(root.join("archive/pc/mod/z_cars.archive"), b"").unwrap();
        fs::write(root.join("archive/pc/mod/a_roads.archive"), b"").unwrap();

        let inv = scan_mods(&root);
        assert_eq!(inv.red4ext.len(), 1);
        assert_eq!(inv.red4ext[0].name, "Codeware");
        assert_eq!(inv.cet.len(), 2);
        assert_eq!(inv.cet[0].name, "config_only");
        assert_eq!(inv.cet[0].version, None);
        assert_eq!(inv.cet[1].name, "my_mod");
        assert_eq!(inv.cet[1].version.as_deref(), Some("1.2.3"));
        assert_eq!(inv.redscript, vec!["dryverpunk"]);
        assert_eq!(inv.tweaks, vec!["handling.yaml"]);
        assert_eq!(inv.redmod.len(), 1);
        assert_eq!(inv.redmod[0].name, "Custom Cars");
        assert_eq!(inv.redmod[0].version.as_deref(), Some("2.0"));
        assert_eq!(inv.archives, vec!["a_roads.archive", "z_cars.archive"]);
        assert_eq!(inv.archives_total, 2);

        let sys = scan_system();
        assert!(sys.os.starts_with("Windows"));
        assert!(sys.logical_cores > 0);
        assert!(sys.ram_mb > 0);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_pe_version_from_system_dll() {
        let kernel32 = Path::new(r"C:\Windows\System32\kernel32.dll");
        if kernel32.exists() {
            let (file_v, prod_v) = read_pe_version(kernel32);
            assert!(file_v.is_some() || prod_v.is_some());
        }
    }
}
