//! Malware check for finished downloads.
//!
//! When a download completes, Ixo hashes the file (SHA-256) on a background thread and:
//! 1. checks the download URL against the local phishing / malware lists (no network),
//! 2. if the user added a VirusTotal API key in Settings, asks VirusTotal what its ~70 antivirus
//!    engines said about that hash. Only the hash leaves the computer, never the file.
//!
//! Without a key, program and script files (.exe, .apk, .bat, ...) are still labelled so people
//! think twice before opening something a stranger sent them, e.g. over WhatsApp.

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Engines that must flag a file before Ixo calls it dangerous; one or two hits are often false
/// positives, so those are shown as "suspicious" without the warning dialog.
const DANGEROUS_MIN_ENGINES: u32 = 3;
/// VirusTotal's free API allows 4 lookups per minute.
const MIN_LOOKUP_SPACING: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq)]
pub enum ScanState {
    Scanning,
    /// VirusTotal knows the file and no engine flagged it.
    Clean {
        total: u32,
    },
    /// One or two engines flagged it, or some marked it suspicious.
    Suspicious {
        flagged: u32,
        total: u32,
    },
    Dangerous {
        malicious: u32,
        total: u32,
        label: String,
        engines: Vec<(String, String)>,
        source: &'static str,
    },
    /// VirusTotal has never seen this file.
    Unknown,
    /// No API key: a program or script file, worth a second look.
    RiskyType,
    /// No API key and nothing notable about the file.
    NotChecked,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub id: u64,
    pub sha256: String,
    pub state: ScanState,
}

impl ScanResult {
    pub fn report_url(&self) -> Option<String> {
        (self.sha256.len() == 64)
            .then(|| format!("https://www.virustotal.com/gui/file/{}", self.sha256))
    }
}

/// Extensions that run code when opened.
const RISKY_EXTENSIONS: &[&str] = &[
    "exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "pif", "cpl", "ps1", "vbs", "vbe",
    "js", "jse", "wsf", "wsh", "hta", "jar", "lnk", "reg", "dll", "apk", "xapk", "apks", "dmg",
    "pkg", "app", "command", "sh", "run", "bin", "appimage", "deb", "rpm", "iso", "img", "docm",
    "xlsm", "pptm",
];

pub fn is_risky_file_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some((_, ext)) = lower.rsplit_once('.') else {
        return false;
    };
    RISKY_EXTENSIONS.contains(&ext)
}

static LAST_LOOKUP: Mutex<Option<Instant>> = Mutex::new(None);
static QUEUE: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);

struct Job {
    id: u64,
    path: String,
    url: String,
    api_key: Option<String>,
    tx: mpsc::Sender<ScanResult>,
}

/// Queues a scan. Jobs run one at a time on a single background thread, so several downloads
/// finishing together never exceed the free VirusTotal rate limit.
pub fn spawn_scan(
    id: u64,
    path: String,
    url: String,
    api_key: Option<String>,
    tx: mpsc::Sender<ScanResult>,
) {
    let job = Job {
        id,
        path,
        url,
        api_key: api_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty()),
        tx,
    };
    let Ok(mut guard) = QUEUE.lock() else {
        return;
    };
    if let Some(sender) = guard.as_ref() {
        match sender.send(job) {
            Ok(()) => return,
            Err(mpsc::SendError(job_back)) => {
                *guard = None;
                start_worker(&mut guard, job_back);
                return;
            }
        }
    }
    start_worker(&mut guard, job);
}

fn start_worker(slot: &mut Option<mpsc::Sender<Job>>, first: Job) {
    let (tx, rx) = mpsc::channel::<Job>();
    let _ = tx.send(first);
    *slot = Some(tx);
    let _ = std::thread::Builder::new()
        .name("ixo-download-scan".to_string())
        .spawn(move || {
            // Exit after a quiet minute so no thread lingers.
            while let Ok(job) = rx.recv_timeout(Duration::from_secs(60)) {
                let result = run_job(&job);
                let _ = job.tx.send(result);
            }
            if let Ok(mut g) = QUEUE.lock() {
                *g = None;
            }
        });
}

fn run_job(job: &Job) -> ScanResult {
    let file_name = std::path::Path::new(&job.path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let sha256 = match crate::browser::updater::sha256_file(std::path::Path::new(&job.path)) {
        Ok(h) => h,
        Err(e) => {
            return ScanResult {
                id: job.id,
                sha256: String::new(),
                state: ScanState::Failed(e),
            }
        }
    };

    // Downloaded from an address on the malware list: dangerous whatever VirusTotal says.
    if crate::filter::threats::check_url(&job.url)
        == Some(crate::filter::threats::ThreatKind::Malware)
    {
        return ScanResult {
            id: job.id,
            sha256,
            state: ScanState::Dangerous {
                malicious: 0,
                total: 0,
                label: "Downloaded from a known malware address".to_string(),
                engines: Vec::new(),
                source: "URLhaus",
            },
        };
    }

    let state = match job.api_key.as_deref() {
        Some(key) => lookup_virustotal(&sha256, key),
        None if is_risky_file_name(&file_name) => ScanState::RiskyType,
        None => ScanState::NotChecked,
    };
    ScanResult {
        id: job.id,
        sha256,
        state,
    }
}

fn wait_for_rate_limit() {
    let Ok(mut last) = LAST_LOOKUP.lock() else {
        return;
    };
    if let Some(prev) = *last {
        let elapsed = prev.elapsed();
        if elapsed < MIN_LOOKUP_SPACING {
            std::thread::sleep(MIN_LOOKUP_SPACING - elapsed);
        }
    }
    *last = Some(Instant::now());
}

fn lookup_virustotal(sha256: &str, api_key: &str) -> ScanState {
    wait_for_rate_limit();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    // Debug builds can point at a local mock server for testing.
    let base = std::env::var("IXO_VIRUSTOTAL_API_BASE")
        .ok()
        .filter(|_| cfg!(debug_assertions))
        .unwrap_or_else(|| "https://www.virustotal.com/api/v3".to_string());
    let url = format!("{base}/files/{sha256}");
    match agent.get(&url).set("x-apikey", api_key).call() {
        Ok(resp) => match resp
            .into_string()
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        {
            Some(body) => state_from_report(&body),
            None => ScanState::Failed("VirusTotal sent an unreadable answer".to_string()),
        },
        Err(ureq::Error::Status(404, _)) => ScanState::Unknown,
        Err(ureq::Error::Status(401, _)) | Err(ureq::Error::Status(403, _)) => {
            ScanState::Failed("VirusTotal API key was rejected".to_string())
        }
        Err(ureq::Error::Status(429, _)) => {
            ScanState::Failed("VirusTotal daily limit reached; try again later".to_string())
        }
        Err(e) => ScanState::Failed(format!("Could not reach VirusTotal: {e}")),
    }
}

fn count(stats: &serde_json::Value, key: &str) -> u32 {
    stats.get(key).and_then(|v| v.as_u64()).unwrap_or(0) as u32
}

/// Turns a VirusTotal `/files/{hash}` response into a verdict.
fn state_from_report(body: &serde_json::Value) -> ScanState {
    let Some(attrs) = body.pointer("/data/attributes") else {
        return ScanState::Failed("VirusTotal answer had no report".to_string());
    };
    let stats = attrs
        .get("last_analysis_stats")
        .cloned()
        .unwrap_or_default();
    let malicious = count(&stats, "malicious");
    let suspicious = count(&stats, "suspicious");
    let total = malicious + suspicious + count(&stats, "undetected") + count(&stats, "harmless");

    if malicious >= DANGEROUS_MIN_ENGINES {
        let label = attrs
            .pointer("/popular_threat_classification/suggested_threat_label")
            .and_then(|v| v.as_str())
            .unwrap_or("malware")
            .to_string();
        let mut engines: Vec<(String, String)> = attrs
            .get("last_analysis_results")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.iter()
                    .filter(|(_, r)| {
                        r.get("category").and_then(|c| c.as_str()) == Some("malicious")
                    })
                    .map(|(name, r)| {
                        (
                            name.clone(),
                            r.get("result")
                                .and_then(|v| v.as_str())
                                .unwrap_or("malicious")
                                .to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        engines.sort();
        engines.truncate(6);
        return ScanState::Dangerous {
            malicious,
            total,
            label,
            engines,
            source: "VirusTotal",
        };
    }
    if malicious > 0 || suspicious > 0 {
        return ScanState::Suspicious {
            flagged: malicious + suspicious,
            total,
        };
    }
    if total == 0 {
        return ScanState::Unknown;
    }
    ScanState::Clean { total }
}

/// One line for the downloads list. `None` when there is nothing worth showing.
pub fn summary(state: &ScanState) -> Option<String> {
    Some(match state {
        ScanState::Scanning => "Checking file for malware...".to_string(),
        ScanState::Clean { total } => format!("No threats found by {total} antivirus engines"),
        ScanState::Suspicious { flagged, total } => {
            format!("{flagged} of {total} antivirus engines flagged this file. Open it only if you trust the sender.")
        }
        ScanState::Dangerous {
            malicious,
            total,
            label,
            source,
            ..
        } => {
            if *total > 0 {
                format!("Dangerous: {malicious} of {total} engines detected {label}")
            } else {
                format!("Dangerous: {label} ({source})")
            }
        }
        ScanState::Unknown => "Not known to VirusTotal yet. Open it only if you trust the sender.".to_string(),
        ScanState::RiskyType => {
            "Program file. Open it only if you trust the sender (add a VirusTotal key in Settings to scan it).".to_string()
        }
        ScanState::NotChecked => return None,
        ScanState::Failed(reason) => format!("Malware check unavailable: {reason}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report_with_many_detections_is_dangerous() {
        let body = json!({"data": {"attributes": {
            "last_analysis_stats": {"malicious": 40, "suspicious": 1, "undetected": 20, "harmless": 0},
            "popular_threat_classification": {"suggested_threat_label": "trojan.agenttesla/msil"},
            "last_analysis_results": {
                "Kaspersky": {"category": "malicious", "result": "HEUR:Trojan.MSIL.Agent"},
                "BitDefender": {"category": "malicious", "result": "Gen:Variant.Agent"},
                "Avast": {"category": "undetected", "result": null}
            }
        }}});
        match state_from_report(&body) {
            ScanState::Dangerous {
                malicious,
                total,
                label,
                engines,
                ..
            } => {
                assert_eq!((malicious, total), (40, 61));
                assert_eq!(label, "trojan.agenttesla/msil");
                assert_eq!(engines.len(), 2);
                assert_eq!(engines[0].0, "BitDefender");
            }
            other => panic!("expected dangerous, got {other:?}"),
        }
    }

    #[test]
    fn few_detections_are_only_suspicious_and_zero_is_clean() {
        let one = json!({"data": {"attributes": {"last_analysis_stats": {"malicious": 1, "undetected": 65}}}});
        assert_eq!(
            state_from_report(&one),
            ScanState::Suspicious {
                flagged: 1,
                total: 66
            }
        );
        let clean = json!({"data": {"attributes": {"last_analysis_stats": {"harmless": 2, "undetected": 68}}}});
        assert_eq!(state_from_report(&clean), ScanState::Clean { total: 70 });
        let empty = json!({"data": {"attributes": {"last_analysis_stats": {}}}});
        assert_eq!(state_from_report(&empty), ScanState::Unknown);
    }

    #[test]
    fn risky_extensions() {
        assert!(is_risky_file_name("Undangan Pernikahan.apk"));
        assert!(is_risky_file_name("setup.EXE"));
        assert!(is_risky_file_name("invoice.pdf.scr"));
        assert!(!is_risky_file_name("foto.jpg"));
        assert!(!is_risky_file_name("README"));
    }

    #[test]
    fn scans_local_file_without_key() {
        let dir = std::env::temp_dir().join(format!("ixo-scan-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hadiah.apk");
        std::fs::write(&file, b"not really an apk").unwrap();
        let (tx, rx) = mpsc::channel();
        spawn_scan(
            7,
            file.to_string_lossy().to_string(),
            "https://example.com/hadiah.apk".to_string(),
            None,
            tx,
        );
        let result = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(result.id, 7);
        assert_eq!(result.sha256.len(), 64);
        assert_eq!(result.state, ScanState::RiskyType);
        assert!(result.report_url().unwrap().ends_with(&result.sha256));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
