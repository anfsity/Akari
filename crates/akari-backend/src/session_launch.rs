//! User-side session handoff, separate from the greeter's bus and runtime.
//!
//! The user launcher redirects output before entering the account's login shell.
//! The fixed shell expression only expands one executable path; desktop argv
//! travels as JSON in the environment, avoiding interpreter-specific escaping.
//! Existing desktop managers own readiness and activation-environment cleanup.

use std::{
    env,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::{
        fs::{OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::session_catalog::{DEFAULT_SESSION_PATH, SessionEntry};
use serde::{Deserialize, Serialize};

pub const START_SESSION: &str = "--start-session";
pub const EXEC_DESKTOP: &str = "--exec-desktop";

#[derive(Deserialize, Serialize)]
struct SessionInvocation {
    session_id: String,
    source: PathBuf,
    command: Vec<String>,
}

pub fn create_session_launch(session: &SessionEntry) -> io::Result<(Vec<String>, Vec<String>)> {
    let executable = env::current_exe()?
        .into_os_string()
        .into_string()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "backend path is not UTF-8"))?;
    let invocation = serde_json::to_string(&SessionInvocation {
        session_id: session.session_id.clone(),
        source: session.source.clone(),
        command: session.exec.clone(),
    })
    .map_err(io::Error::other)?;
    let command = vec![executable.clone(), START_SESSION.to_owned()];
    let mut environment = vec![
        format!("PATH={DEFAULT_SESSION_PATH}"),
        format!("XDG_SESSION_TYPE={}", session.session_type.as_str()),
    ];
    if let Some(desktop_name) = session.desktop_names.first() {
        environment.push(format!("XDG_SESSION_DESKTOP={desktop_name}"));
        environment.push(format!(
            "XDG_CURRENT_DESKTOP={}",
            session.desktop_names.join(":")
        ));
    }
    environment.push(format!("AKARI_SESSION_EXECUTABLE={executable}"));
    environment.push(format!("AKARI_SESSION_INVOCATION={invocation}"));
    if let Ok(splash) = env::var("AKARI_SPLASH_BIN") {
        environment.push(format!("AKARI_SPLASH_BIN={splash}"));
    }
    if let Ok(duration) = env::var("AKARI_SPLASH_DURATION") {
        environment.push(format!("AKARI_SPLASH_DURATION={duration}"));
    }
    if let Ok(enabled) = env::var("AKARI_SPLASH") {
        environment.push(format!("AKARI_SPLASH={enabled}"));
    }
    Ok((command, environment))
}

pub fn start_session() -> io::Result<()> {
    // Shell initialization can print diagnostics before the desktop executor
    // exists. Capture them here so a compositor exit cannot reveal them on VT.
    // Keep a separate startup log: native shell configuration may change the
    // state directory before the executor creates the desktop session log.
    let mut log = open_session_log_or_null("startup")?;
    let shell = env::var_os("SHELL")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "PAM did not supply SHELL"))?;
    let _ = writeln!(log, "event=native_shell_start shell={shell:?}");
    let shell_name = Path::new(&shell).file_name().and_then(|name| name.to_str());
    let shell_args: &[&str] = match shell_name {
        Some("nu") => &[
            "-l",
            "-c",
            "exec $env.AKARI_SESSION_EXECUTABLE --exec-desktop",
        ],
        Some("csh" | "tcsh") => &["-c", "exec \"$AKARI_SESSION_EXECUTABLE\" --exec-desktop"],
        _ => &[
            "-l",
            "-c",
            "exec \"$AKARI_SESSION_EXECUTABLE\" --exec-desktop",
        ],
    };
    let mut command = Command::new(&shell);
    if let Some(name @ ("csh" | "tcsh")) = shell_name {
        command.arg0(format!("-{name}"));
    }
    let error = command
        .args(shell_args)
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log.try_clone()?))
        .exec();
    let _ = writeln!(
        log,
        "event=native_shell_exec_failed shell={shell:?} error={error:?}"
    );
    Err(error)
}

pub fn exec_desktop() -> io::Result<()> {
    let invocation = env::var("AKARI_SESSION_INVOCATION").map_err(io::Error::other)?;
    let invocation: SessionInvocation =
        serde_json::from_str(&invocation).map_err(io::Error::other)?;
    if invocation.command.is_empty() || invocation.command[0].is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "desktop command is empty",
        ));
    }
    let mut log = open_session_log_or_null("session")?;
    let mut command = Command::new(&invocation.command[0]);
    command.args(&invocation.command[1..]);

    // Native configuration owns explicit locale choices. A missing LANG gets
    // a UTF-8 baseline; LC_ALL and category-specific overrides stay intact.
    let language = env::var_os("LANG")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsString::from("C.UTF-8"));
    command.env("LANG", &language);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("AKARI_") {
            command.env_remove(name);
        }
    }
    let _ = writeln!(
        log,
        "event=user_session_initialized session={:?} source={:?} shell={:?} activation_owner=desktop",
        invocation.session_id,
        invocation.source,
        env::var_os("SHELL")
    );
    let _ = writeln!(
        log,
        "LANG={language:?} LC_ALL={:?} LC_CTYPE={:?}",
        env::var_os("LC_ALL"),
        env::var_os("LC_CTYPE")
    );
    match Command::new("locale")
        .arg("charmap")
        .env("LANG", &language)
        .output()
    {
        Ok(output) => {
            let _ = writeln!(
                log,
                "event=locale_checked status={} charmap={:?} diagnostic={:?}",
                output.status,
                String::from_utf8_lossy(&output.stdout).trim(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Err(error) => {
            let _ = writeln!(log, "event=locale_check_failed error={error:?}");
        }
    }
    command
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log.try_clone()?));
    if env::var_os("AKARI_SPLASH").is_some_and(|value| value == "0") {
        let _ = writeln!(log, "event=splash_skipped");
    } else {
        let splash = match env::var_os("AKARI_SPLASH_BIN") {
            Some(path) => PathBuf::from(path),
            None => env::current_exe()?.with_file_name("akari-splash"),
        };
        // This code is the user launcher, not the authentication runtime. A reaped
        // renderer has closed every display FD before the desktop may acquire one.
        // Failure remains optional, and renderer/shell output never reaches the VT.
        match Command::new(&splash)
            .arg("kms")
            .env("AKARI_SPLASH_PARENT_PID", std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log.try_clone()?)
            .status()
        {
            Ok(status) => {
                let _ = writeln!(log, "event=splash_finished status={status}");
            }
            Err(error) => {
                let _ = writeln!(log, "event=splash_unavailable error={error:?}");
            }
        }
    }
    let error = command.exec();
    let _ = writeln!(
        log,
        "event=desktop_exec_failed executable={:?} error={error:?}",
        invocation.command[0]
    );
    Err(error)
}

const MAX_RETAINED_LOGS_PER_STAGE: usize = 10;

fn open_session_log_or_null(stage: &str) -> io::Result<File> {
    if let Ok(log) = create_session_log(stage) {
        return Ok(log);
    }
    // Unwritable state directories must not block login, while still keeping
    // shell and renderer diagnostics off the VT.
    OpenOptions::new().read(true).write(true).open("/dev/null")
}

fn create_session_log(stage: &str) -> io::Result<File> {
    let state = match env::var_os("XDG_STATE_HOME").filter(|value| Path::new(value).is_absolute()) {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(env::var_os("HOME").ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "PAM did not supply HOME")
        })?)
        .join(".local/state"),
    };
    let akari_dir = state.join("akari");
    let directory = akari_dir.join("sessions");
    // Only Akari's own state subdirectories get 0o700; ancestor directories like
    // ~/.local keep normal permissions.
    fs::create_dir_all(&directory)?;
    fs::set_permissions(&akari_dir, fs::Permissions::from_mode(0o700))?;
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
    prune_old_session_logs(&directory, stage, MAX_RETAINED_LOGS_PER_STAGE - 1);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let path = directory.join(format!("{stage}-{timestamp}-{}.log", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
}

fn prune_old_session_logs(directory: &Path, stage: &str, max_to_keep: usize) {
    let prefix = format!("{stage}-");
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut matching: Vec<(u128, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?;
            let rest = name.strip_prefix(&prefix)?.strip_suffix(".log")?;
            let timestamp = rest.split('-').next()?.parse::<u128>().ok()?;
            Some((timestamp, path))
        })
        .collect();
    if matching.len() <= max_to_keep {
        return;
    }
    matching.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| right.1.cmp(&left.1)));
    for (_, path) in matching.into_iter().skip(max_to_keep) {
        let _ = fs::remove_file(path);
    }
}
