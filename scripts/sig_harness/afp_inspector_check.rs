//! Offline check of the libafp inspector's derivation (design R59) — the
//! DLL's own pure `afp_inspector_logic::derive`, run over each given DLL
//! mapped the way the loader maps it (sections at their RVAs) with the
//! `afp_layer_set_mouse_status` export looked up by name.
//!
//! Built and run by `scripts/sig_harness/afp_inspector_check.sh`; never
//! part of the DLL crate. Usage: `afp_inspector_check (resolve|absent)=<dll> …`
//! — exit 1 when any DLL disagrees with its expectation.

use std::process::ExitCode;

use afp_inspector_check::afp_inspector_logic as logic;

fn rd_u16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn rd_u32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn cstr(b: &[u8], o: usize) -> Option<String> {
    let tail = b.get(o..)?;
    let end = tail.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&tail[..end]).into_owned())
}

/// The image (byte `i` = RVA `i`) and the named export's RVA.
fn map(file: &[u8], export: &str) -> Result<(Vec<u8>, Option<usize>), String> {
    if file.get(0..2) != Some(b"MZ") {
        return Err("not a PE file".into());
    }
    let pe = rd_u32(file, 0x3C).ok_or("truncated")? as usize;
    if file.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("no PE signature".into());
    }
    let coff = pe + 4;
    let sections = rd_u16(file, coff + 2).ok_or("truncated")? as usize;
    let opt_size = rd_u16(file, coff + 16).ok_or("truncated")? as usize;
    let opt = coff + 20;
    if rd_u16(file, opt) != Some(0x20B) {
        return Err("not PE32+".into());
    }
    let size_of_image = rd_u32(file, opt + 56).ok_or("truncated")? as usize;
    let size_of_headers = rd_u32(file, opt + 60).ok_or("truncated")? as usize;
    let export_rva = rd_u32(file, opt + 112).ok_or("truncated")? as usize;
    let mut image = vec![0u8; size_of_image];
    let h = size_of_headers.min(file.len()).min(image.len());
    image[..h].copy_from_slice(&file[..h]);
    let table = opt + opt_size;
    for i in 0..sections {
        let s = table + i * 40;
        let vsize = rd_u32(file, s + 8).ok_or("truncated")? as usize;
        let va = rd_u32(file, s + 12).ok_or("truncated")? as usize;
        let raw_size = rd_u32(file, s + 16).ok_or("truncated")? as usize;
        let raw = rd_u32(file, s + 20).ok_or("truncated")? as usize;
        let n = if vsize == 0 { raw_size } else { raw_size.min(vsize) };
        let n = n.min(file.len().saturating_sub(raw));
        let n = n.min(image.len().saturating_sub(va));
        image[va..va + n].copy_from_slice(&file[raw..raw + n]);
    }
    let mut found = None;
    if export_rva != 0 {
        let names = rd_u32(&image, export_rva + 24).ok_or("bad export dir")? as usize;
        let funcs = rd_u32(&image, export_rva + 28).ok_or("bad export dir")? as usize;
        let name_ptrs = rd_u32(&image, export_rva + 32).ok_or("bad export dir")? as usize;
        let ordinals = rd_u32(&image, export_rva + 36).ok_or("bad export dir")? as usize;
        for k in 0..names {
            let np = rd_u32(&image, name_ptrs + k * 4).ok_or("bad names")? as usize;
            if cstr(&image, np).as_deref() == Some(export) {
                let ord = rd_u16(&image, ordinals + k * 2).ok_or("bad ordinals")? as usize;
                found = Some(rd_u32(&image, funcs + ord * 4).ok_or("bad funcs")? as usize);
                break;
            }
        }
    }
    Ok((image, found))
}

fn main() -> ExitCode {
    let mut failed = false;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: afp_inspector_check (resolve|absent)=<dll> ...");
        return ExitCode::from(2);
    }
    for arg in args {
        let Some((expect, path)) = arg.split_once('=') else {
            eprintln!("bad argument (want resolve=<dll> or absent=<dll>): {}", arg);
            return ExitCode::from(2);
        };
        let label = std::path::Path::new(path)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = match std::fs::read(path) {
            Ok(f) => f,
            Err(e) => {
                println!("[{}] {}: unreadable ({})", expect, label, e);
                failed = true;
                continue;
            }
        };
        let result = map(&file, "afp_layer_set_mouse_status")
            .map(|(image, export)| logic::derive(&image, export));
        let ok = match (&result, expect) {
            (Ok(Ok(_)), "resolve") => true,
            (Ok(Err(_)), "absent") => true,
            (Err(_), "absent") => true,
            _ => false,
        };
        let what = match &result {
            Ok(Ok(s)) => format!(
                "RESOLVED walker +0x{:X}, hit-test +0x{:X}, current layer +0x{:X}, tables +0x{:X}, \
                 counts +0x{:X}, display filter +0x{:X}, path builder +0x{:X}",
                s.walker,
                s.hit_test,
                s.current_layer,
                s.layer_tables,
                s.layer_counts,
                s.display_filter,
                s.node_path
            ),
            Ok(Err(m)) => format!("ABSENT ({})", m.describe()),
            Err(e) => format!("ABSENT (not mappable: {})", e),
        };
        println!(
            "[{}] {} ({} bytes): {} -> {}",
            expect,
            label,
            file.len(),
            what,
            if ok { "ok" } else { "UNEXPECTED" }
        );
        failed |= !ok;
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
