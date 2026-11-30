use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use crate::error::{AppError, AppErrorCode};

const HTTPS_PREFIX: &str = "https://";
const MAX_URL_LENGTH: usize = 4_096;
const MAX_ARGUMENT_COUNT: usize = 64;
const MAX_ARGUMENT_LENGTH: usize = 4_096;
const DENIED_SHELL_EXECUTABLES: [&str; 13] = [
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "rundll32.exe",
    "regsvr32.exe",
    "wt.exe",
    "wsl.exe",
    "bash.exe",
    "conhost.exe",
    "openconsole.exe",
];

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// A conservative ASCII HTTPS URL proof. Unicode hosts must use their ASCII/Punycode form.
/// This validates a future system-browser action; it never opens a URL itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedHttpsUrl(String);

impl ValidatedHttpsUrl {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        if value.is_empty() || value.len() > MAX_URL_LENGTH || !value.is_ascii() {
            return Err(invalid_url("HTTPS URL must be nonempty bounded ASCII text"));
        }
        if value.chars().any(|character| {
            character.is_control()
                || character.is_whitespace()
                || matches!(
                    character,
                    '\\' | '<' | '>' | '"' | '`' | '{' | '}' | '|' | '^'
                )
        }) {
            return Err(invalid_url(
                "HTTPS URL cannot contain whitespace, controls, or backslashes",
            ));
        }
        if value
            .as_bytes()
            .get(..HTTPS_PREFIX.len())
            .map(|prefix| !prefix.eq_ignore_ascii_case(HTTPS_PREFIX.as_bytes()))
            .unwrap_or(true)
        {
            return Err(invalid_url("only the HTTPS scheme is allowed"));
        }

        let remainder = &value[HTTPS_PREFIX.len()..];
        let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
        let authority = &remainder[..authority_end];
        validate_authority(authority)?;
        validate_percent_encoding(&remainder[authority_end..])?;
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Typed direct-process launch specification. std::process::Command never invokes a shell.
#[derive(Debug, Clone)]
pub struct ValidatedLaunch {
    executable: PathBuf,
    working_directory: PathBuf,
    arguments: Vec<String>,
}

impl ValidatedLaunch {
    pub fn new(
        executable: &Path,
        working_directory: &Path,
        arguments: Vec<String>,
    ) -> Result<Self, AppError> {
        let executable = canonical_executable(executable)?;
        let working_directory = canonical_directory(working_directory, "working directory")?;
        validate_argument_values(&arguments)?;

        Ok(Self {
            executable,
            working_directory,
            arguments,
        })
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn working_directory(&self) -> &Path {
        &self.working_directory
    }

    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// Native-only proof helper. It is deliberately not registered as a Tauri command.
    pub fn run_and_wait(&self) -> Result<ExitStatus, AppError> {
        Command::new(&self.executable)
            .args(&self.arguments)
            .current_dir(&self.working_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| {
                AppError::new(
                    AppErrorCode::ProcessLaunch,
                    "validated process could not be launched",
                )
            })
    }
}

fn validate_authority(authority: &str) -> Result<(), AppError> {
    if authority.is_empty() || authority.contains(['@', '%', '[', ']']) || authority.len() > 2_048 {
        return Err(invalid_url(
            "HTTPS authority cannot contain credentials, escapes, or ambiguous IP syntax",
        ));
    }

    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') {
                return Err(invalid_url("ambiguous host and port separator"));
            }
            (host, Some(port))
        }
        None => (authority, None),
    };
    if let Some(port) = port {
        if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid_url("HTTPS port must contain only digits"));
        }
        let port = port
            .parse::<u16>()
            .map_err(|_| invalid_url("HTTPS port is outside the valid range"))?;
        if port == 0 {
            return Err(invalid_url("HTTPS port cannot be zero"));
        }
    }

    if host.is_empty() || host.len() > 253 || host.ends_with('.') {
        return Err(invalid_url("HTTPS host is empty or malformed"));
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(invalid_url("HTTPS host contains an invalid DNS label"));
        }
    }
    Ok(())
}

fn validate_percent_encoding(value: &str) -> Result<(), AppError> {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            index += 1;
            continue;
        }
        if index + 2 >= bytes.len()
            || !bytes[index + 1].is_ascii_hexdigit()
            || !bytes[index + 2].is_ascii_hexdigit()
        {
            return Err(invalid_url("URL contains malformed percent encoding"));
        }
        let decoded = (hex_digit(bytes[index + 1]) << 4) | hex_digit(bytes[index + 2]);
        if decoded < 0x20 || decoded == 0x7f || decoded == b'\\' {
            return Err(invalid_url("URL contains an encoded control or backslash"));
        }
        index += 3;
    }
    Ok(())
}

fn hex_digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => 0,
    }
}

/// Canonicalizes an existing Windows executable and rejects unsafe launch hosts.
pub fn canonical_executable(path: &Path) -> Result<PathBuf, AppError> {
    let executable = std::fs::canonicalize(path)
        .map_err(|_| invalid_launch("executable must be an existing canonical path"))?;
    if !executable.is_file() {
        return Err(invalid_launch("executable must be an existing file"));
    }
    if !executable
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("exe"))
    {
        return Err(invalid_launch("executable must have an .exe extension"));
    }
    if let Some(file_name) = executable.file_name().and_then(|value| value.to_str()) {
        if DENIED_SHELL_EXECUTABLES
            .iter()
            .any(|denied| file_name.eq_ignore_ascii_case(denied))
        {
            return Err(invalid_launch(
                "shell, script-host, and indirect-launch executables are not allowed",
            ));
        }
    }
    Ok(executable)
}

/// Canonicalizes an existing directory used as a folder or working directory.
pub fn canonical_directory(path: &Path, role: &'static str) -> Result<PathBuf, AppError> {
    let directory = std::fs::canonicalize(path)
        .map_err(|_| invalid_launch(format!("{role} must be an existing canonical path")))?;
    if !directory.is_dir() {
        return Err(invalid_launch(format!(
            "{role} must be an existing directory"
        )));
    }
    Ok(directory)
}

/// Validates already-resolved argument values. Literal secrets are rejected by the
/// launch-action validator before this point; this function never echoes a value.
pub fn validate_argument_values(arguments: &[String]) -> Result<(), AppError> {
    if arguments.len() > MAX_ARGUMENT_COUNT {
        return Err(invalid_launch("too many arguments"));
    }
    if arguments.iter().any(|argument| {
        argument.is_empty()
            || argument.len() > MAX_ARGUMENT_LENGTH
            || argument.chars().any(char::is_control)
    }) {
        return Err(invalid_launch(
            "arguments must be nonempty bounded strings without NUL or control characters",
        ));
    }
    Ok(())
}

/// Boundary for opening URLs and folders outside the application. Tests provide fakes so
/// no browser, Explorer window, or terminal is opened during automated verification.
pub trait SystemOpener {
    fn open_url(&self, url: &str) -> Result<(), AppError>;
    fn open_folder(&self, path: &Path) -> Result<(), AppError>;
}

/// Boundary for starting typed direct processes. It never accepts a shell command string.
pub trait ProcessSpawner {
    fn spawn_application(&self, launch: &ValidatedLaunch) -> Result<(), AppError>;
    fn spawn_terminal(&self, launch: &ValidatedLaunch) -> Result<(), AppError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemLaunchBackend;

#[cfg(windows)]
impl SystemOpener for SystemLaunchBackend {
    fn open_url(&self, url: &str) -> Result<(), AppError> {
        open_with_shell(url)
    }

    fn open_folder(&self, path: &Path) -> Result<(), AppError> {
        let target = path.to_str().ok_or_else(|| {
            AppError::new(
                AppErrorCode::PathUnavailable,
                "folder path is not valid Unicode",
            )
        })?;
        open_with_shell(target)
    }
}

#[cfg(not(windows))]
impl SystemOpener for SystemLaunchBackend {
    fn open_url(&self, _url: &str) -> Result<(), AppError> {
        Err(unsupported_platform())
    }

    fn open_folder(&self, _path: &Path) -> Result<(), AppError> {
        Err(unsupported_platform())
    }
}

#[cfg(windows)]
impl ProcessSpawner for SystemLaunchBackend {
    fn spawn_application(&self, launch: &ValidatedLaunch) -> Result<(), AppError> {
        let mut command = direct_command(launch, true);
        command
            .spawn()
            .map(|_| ())
            .map_err(|_| process_launch_error())
    }

    fn spawn_terminal(&self, launch: &ValidatedLaunch) -> Result<(), AppError> {
        use std::os::windows::process::CommandExt;

        // The new console owns the child's standard handles, so terminal output stays visible
        // there and is never redirected into Merlin or a log.
        let mut command = direct_command(launch, false);
        command.creation_flags(CREATE_NEW_CONSOLE);
        command
            .spawn()
            .map(|_| ())
            .map_err(|_| process_launch_error())
    }
}

#[cfg(not(windows))]
impl ProcessSpawner for SystemLaunchBackend {
    fn spawn_application(&self, _launch: &ValidatedLaunch) -> Result<(), AppError> {
        Err(unsupported_platform())
    }

    fn spawn_terminal(&self, _launch: &ValidatedLaunch) -> Result<(), AppError> {
        Err(unsupported_platform())
    }
}

#[cfg(windows)]
fn direct_command(launch: &ValidatedLaunch, redirect_stdio: bool) -> Command {
    let mut command = Command::new(launch.executable());
    command
        .args(launch.arguments())
        .current_dir(launch.working_directory());
    if redirect_stdio {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    command
}

#[cfg(windows)]
fn open_with_shell(target: &str) -> Result<(), AppError> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD;

    if target.is_empty() || target.contains('\0') {
        return Err(invalid_launch("system opener target is invalid"));
    }
    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: both UTF-16 buffers are NUL-terminated and live for the duration of the call.
    // The open verb and SW_SHOWNORMAL show command do not grant any additional capability.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SHOW_WINDOW_CMD(1),
        )
    };
    if (result.0 as usize) <= 32 {
        return Err(AppError::new(
            AppErrorCode::ProcessLaunch,
            "the system opener could not open the target",
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn unsupported_platform() -> AppError {
    AppError::new(
        AppErrorCode::UnsupportedPlatform,
        "launch actions are unsupported on this platform",
    )
}

fn process_launch_error() -> AppError {
    AppError::new(
        AppErrorCode::ProcessLaunch,
        "validated process could not be launched",
    )
}

fn invalid_url(message: &str) -> AppError {
    AppError::new(AppErrorCode::InvalidUrl, message)
}

fn invalid_launch(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::InvalidLaunch, message)
}
