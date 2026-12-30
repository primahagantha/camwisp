//! Headless CLI contract and `CAMWISP_*` environment variable alias helpers.
//!
//! All status/version commands are strictly read-only: they never bind network
//! ports, spawn background daemons, or acquire the single-instance GUI guard.

use std::ffi::OsString;
use std::path::PathBuf;

use phonecam_protocol::{DISCOVERY_PORT, SERVICE_PORT};
use serde_json::{json, Value};

use crate::{adb, settings, vcam};

/// Canonical CLI schema version emitted when `--json` is requested.
pub const CLI_SCHEMA_VERSION: u32 = 1;

/// Exit codes documented in `llms.txt` and `README.md`.
pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
pub const EXIT_INVALID_ARGS: i32 = 2;

/// Parsed top-level CLI invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    RunGui { console: bool, phone: bool },
    Help,
    Version { json: bool },
    Status { json: bool },
    Invalid(String),
}

/// Returns the first non-empty UTF-8 value between `primary` (`CAMWISP_*`)
/// and `legacy` (`PHONECAM_*`).
pub fn env_var_alias(primary: &str, legacy: &str) -> Option<String> {
    std::env::var(primary)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var(legacy).ok().filter(|v| !v.trim().is_empty()))
}

/// Returns the first non-empty OS string value between `primary` (`CAMWISP_*`)
/// and `legacy` (`PHONECAM_*`).
pub fn env_var_os_alias(primary: &str, legacy: &str) -> Option<OsString> {
    std::env::var_os(primary)
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os(legacy).filter(|v| !v.is_empty()))
}

/// Parses process arguments (excluding `argv[0]`).
pub fn parse_args<I>(args: I) -> CliAction
where
    I: IntoIterator<Item = String>,
{
    let mut console = false;
    let mut phone = false;
    let mut json = false;
    let mut want_help = false;
    let mut want_version = false;
    let mut want_status = false;

    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => want_help = true,
            "--version" | "-V" => want_version = true,
            "--status" => want_status = true,
            "--json" => json = true,
            "--console" => console = true,
            "--phone" => phone = true,
            other => return CliAction::Invalid(format!("Unknown argument: {other}")),
        }
    }

    if want_help {
        return CliAction::Help;
    }
    if phone && (want_version || want_status) {
        return CliAction::Invalid("--phone requires GUI mode".to_string());
    }
    if want_version && want_status {
        return CliAction::Invalid("Cannot combine --version and --status".to_string());
    }
    if want_version {
        if console {
            return CliAction::Invalid("--console cannot be combined with --version".to_string());
        }
        return CliAction::Version { json };
    }
    if want_status {
        if console {
            return CliAction::Invalid("--console cannot be combined with --status".to_string());
        }
        return CliAction::Status { json };
    }
    if json {
        return CliAction::Invalid("--json requires --status or --version".to_string());
    }

    CliAction::RunGui { console, phone }
}

/// Returns CLI usage text and exit code documentation.
pub fn format_usage() -> &'static str {
    "CamWisp Desktop (Android-to-PC webcam)\n\
     Usage:\n\
       camwisp [--console] [--phone]\n\
       camwisp --version [--json]\n\
       camwisp --status [--json]\n\
       camwisp --help\n\
     \n\
     Options:\n\
       --phone        Select Android phone on startup (Windows)\n\
       --console      Attach to parent console or open a debug console window\n\
       --version, -V  Print version metadata and exit\n\
       --status       Print read-only local diagnostics without launching the GUI\n\
       --json         Emit structured JSON (valid with --version or --status)\n\
       --help, -h     Print this help message and exit\n\
     \n\
     Environment variables:\n\
       CAMWISP_PORT (alias: PHONECAM_PORT)         Override TCP port (default 48721)\n\
       CAMWISP_DATA_DIR (alias: PHONECAM_DATA_DIR) Override profile/settings directory\n\
       CAMWISP_ADB_PATH (alias: PHONECAM_ADB_PATH) Override adb executable path\n\
     \n\
     Exit codes:\n\
       0  Success\n\
       1  Runtime error\n\
       2  Invalid command-line argument\n"
}

fn effective_protocol_port() -> u16 {
    env_var_alias("CAMWISP_PORT", "PHONECAM_PORT")
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(SERVICE_PORT)
}

/// Formats `--version` output as plain text or structured JSON.
pub fn format_version(json_output: bool) -> String {
    let version = env!("CARGO_PKG_VERSION");
    if json_output {
        json!({
            "schema_version": CLI_SCHEMA_VERSION,
            "product": "CamWisp",
            "version": version,
            "protocol_port": effective_protocol_port(),
            "discovery_port": DISCOVERY_PORT,
        })
        .to_string()
    } else {
        format!("CamWisp {version}")
    }
}

/// Collects a read-only local status snapshot suitable for CLI inspection and agents.
/// Never logs secrets, pairing tokens, or device identities.
pub fn collect_status() -> Value {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from));
    let data_dir = settings::data_dir();
    let settings_present = settings::settings_path().is_file();
    let adb_path = adb::Adb::locate(exe_dir.as_deref())
        .ok()
        .map(|a| a.path().display().to_string());
    let vcam_path =
        vcam::Registrar::locate(exe_dir.as_deref()).map(|r| r.path().display().to_string());
    let ort_dylib_present = phonecam_media::ml_vision::discover_ort_dylib(None).is_some();

    #[cfg(windows)]
    let framebus_path = Some(r"C:\ProgramData\PhoneCam\framebuffer-v2.bin".to_string());
    #[cfg(not(windows))]
    let framebus_path: Option<String> = None;

    let framebus_present = framebus_path
        .as_deref()
        .map(|p| std::path::Path::new(p).is_file())
        .unwrap_or(false);

    json!({
        "schema_version": CLI_SCHEMA_VERSION,
        "product": "CamWisp",
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "protocol_port": effective_protocol_port(),
        "discovery_port": DISCOVERY_PORT,
        "data_dir": data_dir.display().to_string(),
        "settings_present": settings_present,
        "adb_available": adb_path.is_some(),
        "adb_path": adb_path,
        "vcam_registrar_available": vcam_path.is_some(),
        "vcam_registrar_path": vcam_path,
        "framebus_path": framebus_path,
        "framebus_present": framebus_present,
        "ort_dylib_present": ort_dylib_present,
    })
}

/// Formats a status snapshot as human-readable text or compact JSON.
pub fn format_status(status: &Value, json_output: bool) -> String {
    if json_output {
        return status.to_string();
    }

    let version = status["version"].as_str().unwrap_or("unknown");
    let platform = status["platform"].as_str().unwrap_or("unknown");
    let arch = status["arch"].as_str().unwrap_or("unknown");
    let port = status["protocol_port"].as_u64().unwrap_or(0);
    let data_dir = status["data_dir"].as_str().unwrap_or("");
    let settings_present = status["settings_present"].as_bool().unwrap_or(false);
    let adb_available = status["adb_available"].as_bool().unwrap_or(false);
    let vcam_available = status["vcam_registrar_available"]
        .as_bool()
        .unwrap_or(false);
    let framebus_present = status["framebus_present"].as_bool().unwrap_or(false);
    let ort_present = status["ort_dylib_present"].as_bool().unwrap_or(false);

    format!(
        "CamWisp {version} ({platform}/{arch})\n\
           protocol_port: {port}\n\
           discovery_port: {DISCOVERY_PORT}\n\
           data_dir: {data_dir}\n\
           settings_present: {settings_present}\n\
           adb_available: {adb_available}\n\
           vcam_registrar_available: {vcam_available}\n\
           framebus_present: {framebus_present}\n\
           ort_dylib_present: {ort_present}"
    )
}

/// Writes a line to stdout or stderr, handling Windows `windows_subsystem = "windows"`
/// binaries cleanly for both redirected pipes and interactive parent terminals.
pub fn write_line(text: &str, is_error: bool) {
    let mut payload = text.as_bytes().to_vec();
    if !payload.ends_with(b"\n") {
        payload.push(b'\n');
    }

    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
        use windows::Win32::Storage::FileSystem::WriteFile;
        use windows::Win32::System::Console::{
            AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
        };

        let std_id = if is_error {
            STD_ERROR_HANDLE
        } else {
            STD_OUTPUT_HANDLE
        };

        let valid = |h: HANDLE| !h.is_invalid() && !h.0.is_null() && h != INVALID_HANDLE_VALUE;

        // SAFETY: `GetStdHandle` queries the current process standard handle without
        // dereferencing pointers. If redirected to a pipe/file, the handle is already valid.
        let mut handle = unsafe { GetStdHandle(std_id) }.ok().filter(|h| valid(*h));
        if handle.is_none() {
            // SAFETY: Attaches to the parent console when launched interactively from a
            // terminal without redirected stdout/stderr; failure is ignored cleanly.
            unsafe {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
                handle = GetStdHandle(std_id).ok().filter(|h| valid(*h));
            }
        }

        if let Some(h) = handle {
            let mut offset = 0usize;
            while offset < payload.len() {
                let mut written = 0u32;
                // SAFETY: `h` was verified valid, `payload[offset..]` is readable memory,
                // and `written` is a valid stack out-parameter.
                let ok =
                    unsafe { WriteFile(h, Some(&payload[offset..]), Some(&mut written), None) }
                        .is_ok();
                if !ok || written == 0 {
                    break;
                }
                offset += written as usize;
            }
        }
    }

    #[cfg(not(windows))]
    {
        use std::io::Write;
        if is_error {
            let _ = std::io::stderr().write_all(&payload);
        } else {
            let _ = std::io::stdout().write_all(&payload);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_cli_flags_and_rejects_invalid_combos() {
        assert_eq!(
            parse_args(Vec::<String>::new()),
            CliAction::RunGui {
                console: false,
                phone: false
            }
        );
        assert_eq!(
            parse_args(["--console".into()]),
            CliAction::RunGui {
                console: true,
                phone: false
            }
        );
        assert_eq!(
            parse_args(["--phone".into()]),
            CliAction::RunGui {
                console: false,
                phone: true
            }
        );
        assert!(matches!(
            parse_args(["--phone".into(), "--status".into()]),
            CliAction::Invalid(_)
        ));
        assert_eq!(parse_args(["--help".into()]), CliAction::Help);
        assert_eq!(parse_args(["-h".into()]), CliAction::Help);
        assert_eq!(
            parse_args(["--version".into()]),
            CliAction::Version { json: false }
        );
        assert_eq!(
            parse_args(["--version".into(), "--json".into()]),
            CliAction::Version { json: true }
        );
        assert_eq!(
            parse_args(["--status".into()]),
            CliAction::Status { json: false }
        );
        assert_eq!(
            parse_args(["--status".into(), "--json".into()]),
            CliAction::Status { json: true }
        );
        assert!(matches!(
            parse_args(["--json".into()]),
            CliAction::Invalid(_)
        ));
        assert!(matches!(
            parse_args(["--version".into(), "--status".into()]),
            CliAction::Invalid(_)
        ));
        assert!(matches!(
            parse_args(["--status".into(), "--console".into()]),
            CliAction::Invalid(_)
        ));
        assert!(matches!(
            parse_args(["--nope".into()]),
            CliAction::Invalid(_)
        ));
    }

    #[test]
    fn formats_version_and_status_json_with_schema_version() {
        let ver_json: Value = serde_json::from_str(&format_version(true)).expect("valid json");
        assert_eq!(ver_json["schema_version"], CLI_SCHEMA_VERSION);
        assert_eq!(ver_json["product"], "CamWisp");
        assert_eq!(ver_json["discovery_port"], DISCOVERY_PORT);

        let status = collect_status();
        let status_json: Value =
            serde_json::from_str(&format_status(&status, true)).expect("valid json");
        assert_eq!(status_json["schema_version"], CLI_SCHEMA_VERSION);
        assert_eq!(status_json["product"], "CamWisp");
        assert!(status_json["adb_available"].is_boolean());
        assert!(status_json["vcam_registrar_available"].is_boolean());
    }

    #[test]
    fn status_checks_the_same_desktop_settings_as_the_app() {
        assert_eq!(collect_status()["settings_present"], false);
        std::fs::write(settings::settings_path(), b"{}").expect("write desktop settings");
        assert_eq!(collect_status()["settings_present"], true);
    }

    #[test]
    fn env_alias_prefers_primary_and_falls_back_to_legacy() {
        let primary = "CAMWISP_TEST_ALIAS_PRIMARY_UNIT";
        let legacy = "PHONECAM_TEST_ALIAS_LEGACY_UNIT";
        std::env::remove_var(primary);
        std::env::remove_var(legacy);
        assert_eq!(env_var_alias(primary, legacy), None);

        std::env::set_var(legacy, "legacy-val");
        assert_eq!(
            env_var_alias(primary, legacy).as_deref(),
            Some("legacy-val")
        );

        std::env::set_var(primary, "");
        assert_eq!(
            env_var_alias(primary, legacy).as_deref(),
            Some("legacy-val")
        );

        std::env::set_var(primary, "primary-val");
        assert_eq!(
            env_var_alias(primary, legacy).as_deref(),
            Some("primary-val")
        );

        std::env::remove_var(primary);
        std::env::remove_var(legacy);
    }
}
