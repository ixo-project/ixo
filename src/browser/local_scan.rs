//! Malware checks for downloads that work offline, with no account or API key.
//!
//! 1. File tricks that scams rely on (common in files sent over WhatsApp): a program named like
//!    a photo or PDF (`foto.jpg.apk`, `surat.pdf.exe`), a "PDF" or "photo" that is really a
//!    Windows program or Android app inside, and hidden right-to-left characters in the name.
//! 2. The antivirus already on the computer: Microsoft Defender on Windows, ClamAV on Linux when
//!    installed. macOS gets the quarantine flag so Gatekeeper and XProtect check the file when it
//!    is opened.
//!
//! Nothing about the file leaves the computer on this path.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvVerdict {
    Clean {
        engine: &'static str,
    },
    Threat {
        engine: &'static str,
        name: String,
    },
    /// No usable antivirus, or it could not scan this file.
    Unavailable,
}

/// Extensions people expect to be harmless documents or media.
const HARMLESS_LOOKING: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "jpg", "jpeg", "png", "gif",
    "webp", "heic", "bmp", "mp3", "mp4", "m4a", "mov", "avi", "mkv", "wav", "ogg", "opus", "csv",
];

/// Office formats that are ZIP files on the inside.
const ZIP_BASED_DOCS: &[&str] = &["docx", "xlsx", "pptx"];

fn extension_of(name: &str) -> Option<String> {
    name.rsplit_once('.')
        .map(|(_, e)| e.trim().to_ascii_lowercase())
}

/// Characters that make a name display differently from what it is (e.g. `gpj.exe` shown as
/// `exe.jpg`), or that hide the real extension.
fn has_hidden_text_trick(name: &str) -> bool {
    name.chars().any(|c| {
        matches!(
            c,
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}'
        )
    })
}

/// `foto.jpg.apk`, `surat tilang.pdf.exe`, `invoice.pdf      .scr`.
fn double_extension(name: &str) -> Option<(String, String)> {
    let lower = name.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    let outer = parts.pop()?.trim().to_string();
    let inner = parts.pop()?.trim().to_string();
    let outer_is_program = super::download_scan::is_risky_file_name(&format!("x.{outer}"));
    (outer_is_program && HARMLESS_LOOKING.contains(&inner.as_str())).then_some((inner, outer))
}

fn read_head_and_tail(path: &Path, len: usize) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut head = vec![0u8; len.min(size as usize)];
    f.read_exact(&mut head)?;
    let tail_len = (len as u64).min(size);
    f.seek(SeekFrom::Start(size - tail_len))?;
    let mut tail = vec![0u8; tail_len as usize];
    f.read_exact(&mut tail)?;
    Ok((head, tail))
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// What the file really is, when its first bytes say it is a program.
fn program_kind(head: &[u8], tail: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"MZ") {
        return Some("a Windows program");
    }
    if head.starts_with(b"\x7fELF") {
        return Some("a Linux program");
    }
    if head.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) || head.starts_with(&[0xCA, 0xFE, 0xBA, 0xBE]) {
        return Some("a Mac program");
    }
    if head.starts_with(b"PK\x03\x04") {
        // The ZIP's file list sits at the end; Android apps always carry these two entries.
        let is_apk = [head, tail].iter().any(|chunk| {
            contains(chunk, b"AndroidManifest.xml") || contains(chunk, b"classes.dex")
        });
        if is_apk {
            return Some("an Android app");
        }
    }
    None
}

/// Returns a short description when the file uses a known disguise.
pub fn disguise_check(path: &Path, file_name: &str) -> Option<String> {
    if has_hidden_text_trick(file_name) {
        return Some(
            "File name hides its real type with invisible text-direction characters".to_string(),
        );
    }
    if let Some((inner, outer)) = double_extension(file_name) {
        return Some(format!(
            "Program disguised as a .{inner} file (it is really .{outer})"
        ));
    }
    let ext = extension_of(file_name)?;
    if !HARMLESS_LOOKING.contains(&ext.as_str()) {
        return None;
    }
    let (head, tail) = read_head_and_tail(path, 64 * 1024).ok()?;
    let kind = program_kind(&head, &tail)?;
    // A .docx is a ZIP too; only an app hidden inside one is a disguise.
    if ZIP_BASED_DOCS.contains(&ext.as_str()) && kind != "an Android app" {
        return None;
    }
    Some(format!("This .{ext} file is really {kind}"))
}

// ---------------------------------------------------------------------------------------------
// The computer's own antivirus
// ---------------------------------------------------------------------------------------------

#[cfg_attr(not(windows), allow(dead_code))]
/// Parses `MpCmdRun.exe -Scan` output (exit code 2 means threats were found).
fn parse_defender_output(exit_code: Option<i32>, output: &str) -> AvVerdict {
    match exit_code {
        Some(0) => AvVerdict::Clean {
            engine: "Microsoft Defender",
        },
        Some(2) => {
            let name = output
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    (k.trim().eq_ignore_ascii_case("Threat")).then(|| v.trim().to_string())
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "malware".to_string());
            AvVerdict::Threat {
                engine: "Microsoft Defender",
                name,
            }
        }
        _ => AvVerdict::Unavailable,
    }
}

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
/// Parses `clamdscan` / `clamscan --no-summary` output (exit 0 clean, 1 infected, 2 error).
fn parse_clamav_output(exit_code: Option<i32>, output: &str) -> AvVerdict {
    match exit_code {
        Some(0) => AvVerdict::Clean { engine: "ClamAV" },
        Some(1) => {
            let name = output
                .lines()
                .find_map(|l| l.trim().strip_suffix(" FOUND"))
                .and_then(|l| l.rsplit_once(": ").map(|(_, n)| n.trim().to_string()))
                .unwrap_or_else(|| "malware".to_string());
            AvVerdict::Threat {
                engine: "ClamAV",
                name,
            }
        }
        _ => AvVerdict::Unavailable,
    }
}

#[cfg(target_os = "windows")]
fn defender_cli() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    // Current Defender platform first (updated monthly), then the in-box copy.
    if let Some(data) = std::env::var_os("ProgramData") {
        let platform = PathBuf::from(data).join(r"Microsoft\Windows Defender\Platform");
        if let Ok(entries) = std::fs::read_dir(&platform) {
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path().join("MpCmdRun.exe"))
                .filter(|p| p.is_file())
                .collect();
            dirs.sort();
            if let Some(newest) = dirs.pop() {
                return Some(newest);
            }
        }
    }
    let program_files = std::env::var_os("ProgramFiles")?;
    let inbox = PathBuf::from(program_files).join(r"Windows Defender\MpCmdRun.exe");
    inbox.is_file().then_some(inbox)
}

/// Scans one file with the antivirus that is already on this computer.
pub fn os_antivirus_scan(path: &Path, heavy_scan_ok: bool) -> AvVerdict {
    #[cfg(target_os = "windows")]
    {
        use crate::ipc::NoConsole;
        let _ = heavy_scan_ok;
        let Some(cli) = defender_cli() else {
            return AvVerdict::Unavailable;
        };
        let Ok(out) = std::process::Command::new(cli)
            .args(["-Scan", "-ScanType", "3", "-DisableRemediation", "-File"])
            .arg(path)
            .no_console()
            .output()
        else {
            return AvVerdict::Unavailable;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        parse_defender_output(out.status.code(), &text)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::process::{Command, Stdio};
        let on_path = |bin: &str| {
            std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
                .unwrap_or(false)
        };
        let run = |cmd: &mut Command| -> Option<AvVerdict> {
            let out = cmd
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()?;
            match parse_clamav_output(out.status.code(), &String::from_utf8_lossy(&out.stdout)) {
                AvVerdict::Unavailable => None,
                v => Some(v),
            }
        };
        // The ClamAV daemon is fast and keeps its database loaded.
        if on_path("clamdscan") {
            if let Some(v) = run(Command::new("clamdscan")
                .args(["--no-summary", "--fdpass"])
                .arg(path))
            {
                return v;
            }
        }
        // clamscan loads the whole database (about 1 GB of RAM for a few seconds), so it only
        // runs for files that can actually carry code.
        if heavy_scan_ok && on_path("clamscan") {
            if let Some(v) = run(Command::new("nice")
                .args(["-n", "10", "clamscan", "--no-summary"])
                .arg(path))
            {
                return v;
            }
        }
        AvVerdict::Unavailable
    }
    #[cfg(target_os = "macos")]
    {
        let _ = heavy_scan_ok;
        mark_quarantined(path);
        AvVerdict::Unavailable
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = (path, heavy_scan_ok);
        AvVerdict::Unavailable
    }
}

/// Gives the file macOS's quarantine flag (if the download did not already get one), so
/// Gatekeeper and XProtect check it the first time it is opened.
#[cfg(target_os = "macos")]
fn mark_quarantined(path: &Path) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return;
    };
    let name = c"com.apple.quarantine";
    unsafe {
        if libc::getxattr(cpath.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0, 0, 0) >= 0 {
            return;
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let value = format!("0081;{secs:x};Ixo;");
        libc::setxattr(
            cpath.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        );
    }
}

/// `ixo --av-self-test`: writes the harmless EICAR antivirus test file and scans it, so CI can
/// show that the computer's antivirus is reached. Exit code 0 when a threat was reported.
pub fn run_self_test() -> i32 {
    // Built at run time so the repository itself never contains the test signature.
    let eicar = [
        "X5O!P%@AP[4\\PZX54(P^)7CC)7}$",
        "EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*",
    ]
    .concat();
    let dir = std::env::temp_dir().join(format!("ixo-av-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("eicar-test.com");
    if std::fs::write(&file, eicar.as_bytes()).is_err() {
        println!("[AV self-test] could not write the test file (an antivirus may have blocked it)");
        return 0;
    }
    let verdict = os_antivirus_scan(&file, true);
    println!("[AV self-test] verdict: {verdict:?}");
    let _ = std::fs::remove_dir_all(&dir);
    match verdict {
        AvVerdict::Threat { .. } => 0,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_double_extensions_and_hidden_text() {
        assert!(double_extension("Undangan Pernikahan.pdf.apk").is_some());
        assert!(double_extension("foto.JPG.exe").is_some());
        assert!(double_extension("setup.exe").is_none());
        assert!(double_extension("laporan.final.pdf").is_none());
        assert!(double_extension("backup.tar.gz").is_none());
        assert!(has_hidden_text_trick("photo\u{202E}gpj.exe"));
        assert!(!has_hidden_text_trick("foto liburan.jpg"));
    }

    fn write_temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ixo-local-scan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn spots_programs_pretending_to_be_documents() {
        let pdf_exe = write_temp("tagihan.pdf", b"MZ\x90\x00 this is a program");
        assert!(disguise_check(&pdf_exe, "tagihan.pdf")
            .unwrap()
            .contains("Windows program"));

        let mut apk = b"PK\x03\x04".to_vec();
        apk.extend_from_slice(&[0u8; 100]);
        apk.extend_from_slice(b"AndroidManifest.xml classes.dex");
        let jpg_apk = write_temp("foto.jpg", &apk);
        assert!(disguise_check(&jpg_apk, "foto.jpg")
            .unwrap()
            .contains("Android app"));
        let docx_apk = write_temp("surat.docx", &apk);
        assert!(disguise_check(&docx_apk, "surat.docx")
            .unwrap()
            .contains("Android app"));

        let real_docx = write_temp("surat2.docx", b"PK\x03\x04 word/document.xml");
        assert_eq!(disguise_check(&real_docx, "surat2.docx"), None);
        let real_pdf = write_temp("asli.pdf", b"%PDF-1.7 hello");
        assert_eq!(disguise_check(&real_pdf, "asli.pdf"), None);
        let real_apk = write_temp("app.apk", &apk);
        assert_eq!(disguise_check(&real_apk, "app.apk"), None);
    }

    #[test]
    fn parses_defender_results() {
        let found = "Scan starting...\r\nScan finished.\r\nScanning C:\\x\\a.exe found 1 threats.\r\n\r\n\
                     <=====LIST OF DETECTED THREATS=====>\r\n----- Threat information -----\r\n\
                     Threat                  : Trojan:AndroidOS/SpyNote.A!MTB\r\nResources               : 1 total\r\n";
        assert_eq!(
            parse_defender_output(Some(2), found),
            AvVerdict::Threat {
                engine: "Microsoft Defender",
                name: "Trojan:AndroidOS/SpyNote.A!MTB".to_string()
            }
        );
        assert_eq!(
            parse_defender_output(Some(0), "Scan finished."),
            AvVerdict::Clean {
                engine: "Microsoft Defender"
            }
        );
        assert_eq!(
            parse_defender_output(Some(-2147024891), ""),
            AvVerdict::Unavailable
        );
        assert_eq!(parse_defender_output(None, ""), AvVerdict::Unavailable);
    }

    #[test]
    fn parses_clamav_results() {
        assert_eq!(
            parse_clamav_output(
                Some(1),
                "/home/a/Downloads/x.apk: Andr.Trojan.SpyNote-1 FOUND\n"
            ),
            AvVerdict::Threat {
                engine: "ClamAV",
                name: "Andr.Trojan.SpyNote-1".to_string()
            }
        );
        assert_eq!(
            parse_clamav_output(Some(0), "/home/a/x.pdf: OK\n"),
            AvVerdict::Clean { engine: "ClamAV" }
        );
        assert_eq!(
            parse_clamav_output(Some(2), "ERROR"),
            AvVerdict::Unavailable
        );
    }
}
