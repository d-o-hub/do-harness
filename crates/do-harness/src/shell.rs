//! Locating a usable `bash` across platforms.
//!
//! Windows makes this non-obvious. A bare `bash` on `PATH` can resolve to the
//! WSL launcher in `System32`, which is not Git Bash: with no distribution
//! installed it exits non-zero and writes nothing useful, so every shell
//! invocation fails with an empty diagnostic. Git Bash ships at a small set of
//! well-known locations, so resolve those first and only then fall back to
//! `PATH`.
//!
//! The candidate list is a pure function so it can be tested on any host.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(crate) const PROCESS_CLEANUP_BUDGET: Duration = Duration::from_secs(2);

#[cfg(windows)]
const EXITED_LEADER_KILL_SCRIPT: &str = r"
$root = [int]$env:DO_HARNESS_KILL_ROOT_PID
$processes = @(Get-CimInstance Win32_Process -ErrorAction Stop | Select-Object ProcessId, ParentProcessId)
$ids = @($root)
for ($index = 0; $index -lt $ids.Count; $index++) {
    $parent = $ids[$index]
    $children = @($processes | Where-Object { $_.ParentProcessId -eq $parent } | ForEach-Object { $_.ProcessId })
    foreach ($child in $children) {
        if ($ids -notcontains $child) {
            $ids += $child
        }
    }
}
for ($index = $ids.Count - 1; $index -ge 0; $index--) {
    Stop-Process -Id $ids[$index] -Force -ErrorAction SilentlyContinue
}
";

/// Well-known Git Bash locations, most specific first.
///
/// `%ProgramFiles%` is the default install root; `%LOCALAPPDATA%` covers
/// per-user installs. Both `Git\bin` (wrapper) and `Git\usr\bin` (real binary)
/// contain a usable `bash`.
#[must_use]
pub fn windows_bash_candidates() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
        if let Some(base) = std::env::var_os(var) {
            roots.push(PathBuf::from(base).join("Git"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Programs").join("Git"));
    }
    let mut out = Vec::new();
    for root in roots {
        out.push(root.join("bin").join("bash.exe"));
        out.push(root.join("usr").join("bin").join("bash.exe"));
    }
    out
}

/// Resolves the `bash` executable to invoke.
///
/// On Windows the first existing Git Bash candidate wins; when none exists the
/// bare name is returned so the caller gets an ordinary "not found" error
/// instead of a hard-coded path that cannot work. On other platforms this is
/// always `bash`.
#[must_use]
pub fn bash_program() -> PathBuf {
    if cfg!(windows) {
        if let Some(found) = windows_bash_candidates()
            .into_iter()
            .find(|candidate| candidate.is_file())
        {
            return found;
        }
    }
    PathBuf::from("bash")
}

/// A `Command` for bash, resolved via [`bash_program`].
#[must_use]
pub fn bash() -> Command {
    Command::new(bash_program())
}

/// Resolves a program name that may be a POSIX shell.
///
/// Returns the resolved path for `bash` (and `sh`, which Windows does not ship
/// either) and the name unchanged for everything else. Used where a program
/// comes from configuration rather than from this crate, so a stock
/// `["bash", "scripts/…"]` sensor keeps working on Windows.
#[must_use]
pub fn resolve_program(program: &str) -> PathBuf {
    let stem = std::path::Path::new(program)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(program);
    if stem == "bash" {
        return bash_program();
    }
    if stem == "sh" && cfg!(windows) {
        // Git Bash's own `sh` sits beside its `bash`.
        if let Some(bash) = windows_bash_candidates()
            .into_iter()
            .find(|candidate| candidate.is_file())
        {
            let sh = bash.with_file_name("sh.exe");
            if sh.is_file() {
                return sh;
            }
            return bash;
        }
    }
    if program == "do-harness" || (cfg!(windows) && program == "do-harness.exe") {
        // A sensor argv naming the harness itself resolves to the running
        // binary, so `["do-harness", "loc"]` works in a dev checkout where
        // the binary is not on `PATH`.
        if let Some(exe) = self_executable() {
            return exe;
        }
    }
    PathBuf::from(program)
}

/// The binary that is running now, even if it was replaced on disk mid-run.
///
/// A `verify` run executes sensors in sequence, and the `test` sensor relinks
/// `target/debug/do-harness` while that same process is still running. Linux
/// then reports the running executable as `…/do-harness (deleted)`, which no
/// longer [`Path::is_file`], so a self-reference (`["do-harness", "docs",
/// "sync"]`) would fall through to a `PATH` lookup and execute *another*
/// checkout's binary — the failure the `docs-sync` port hit (#684): the
/// installed binary predated the `docs` subcommand and answered
/// `unrecognized subcommand 'docs'`.
///
/// The stripped path names the replacement relinked from the same sources, so
/// resolving it keeps the self-reference meaning *this workspace's* build.
///
/// Resolving our own binary to run ourselves is not a security boundary: the
/// caller already executes this binary, and the path only names the child to
/// spawn.
pub(crate) fn self_executable() -> Option<PathBuf> {
    // nosemgrep: rust.lang.security.current-exe.current-exe
    let exe = std::env::current_exe().ok()?;
    if exe.is_file() {
        return Some(exe);
    }
    let stripped = strip_deleted_marker(&exe)?;
    stripped.is_file().then_some(stripped)
}

/// Removes the kernel's ` (deleted)` marker from an executable path.
///
/// `/proc/self/exe` gains that suffix once the file it names is unlinked
/// (replaced by a relink); nothing else adds it, so its absence means the
/// path is not recoverable this way.
fn strip_deleted_marker(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let stripped = name.strip_suffix(" (deleted)")?;
    Some(path.with_file_name(stripped))
}

/// Starts a child in a private POSIX process group for descendant cleanup.
pub(crate) fn configure_process_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = command;
}

/// Terminates a child and its ordinary descendants.
///
/// On POSIX, callers must use [`configure_process_group`] before spawning so
/// this can kill the child's private process group. On Windows, `taskkill /T /F`
/// walks the process tree. A failed tree-kill command still falls back to
/// terminating and reaping the direct child.
pub fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let pid = child.id();
        let taskkill = std::env::var_os("SystemRoot").map_or_else(
            || PathBuf::from("taskkill"),
            |root| PathBuf::from(root).join("System32").join("taskkill.exe"),
        );
        let killed = Command::new(taskkill)
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if killed {
            let _ = child.wait();
            return;
        }
    }
    #[cfg(unix)]
    {
        let group = format!("-{}", child.id());
        let killed = Command::new("/bin/kill")
            .args(["-KILL", "--", &group])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !killed {
            let _ = Command::new("kill")
                .args(["-KILL", "--", &group])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub(crate) fn kill_tree_after_exit(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let pid = child.id();
        let powershell = std::env::var_os("SystemRoot").map_or_else(
            || PathBuf::from("powershell"),
            |root| {
                PathBuf::from(root)
                    .join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("powershell.exe")
            },
        );
        let killed = Command::new(powershell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                EXITED_LEADER_KILL_SCRIPT,
            ])
            .env("DO_HARNESS_KILL_ROOT_PID", pid.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if killed {
            let _ = child.kill();
            let _ = child.wait();
        } else {
            kill_tree(child);
        }
    }
    #[cfg(not(windows))]
    kill_tree(child);
}

/// Builds a `Command` for a program that may be a POSIX shell or a Windows
/// command shim.
///
/// Two Windows specifics are handled here:
///
/// * `bash`/`sh` resolve to Git Bash (see [`resolve_program`]).
/// * `npm`, `npx`, and `pnpm` are installed as `.cmd` batch shims. Rust's
///   `Command::new` cannot execute those — on Windows it relies on
///   `CreateProcess`, which runs `.exe` images but not batch files, and a
///   bare name is not searched for a `.cmd` suffix. Spawning one therefore
///   fails with "program not found", which would break every generated
///   Node-pack sensor (`["npm", "run", "typecheck"]`) on Windows. Batch shims
///   are launched through `cmd /C`, the documented way to run them.
#[must_use]
pub fn command(program: &str, args: &[String]) -> Command {
    if cfg!(windows) {
        if let Some(shim) = windows_batch_shim(program) {
            let mut command = Command::new("cmd");
            command.arg("/C").arg(shim);
            command.args(args);
            return command;
        }
    }
    let mut command = Command::new(resolve_program(program));
    command.args(args);
    command
}

/// Finds a `.cmd`/`.bat` shim for `program` on `PATH`, if any.
///
/// Only consulted when `program` is a bare name: an explicit path or a name
/// with an extension is used as given. (`Path::join` replaces the base when the
/// component is absolute, so an unguarded join would let a caller's absolute
/// path be probed against every `PATH` entry.)
#[must_use]
pub fn windows_batch_shim(program: &str) -> Option<PathBuf> {
    let path = std::path::Path::new(program);
    if path.extension().is_some() || path.is_absolute() || program.contains('/') {
        return None;
    }
    let search = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&search) {
        if !dir.is_absolute() {
            continue;
        }
        for ext in ["cmd", "bat"] {
            let candidate = dir.join(format!("{program}.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Whether a failed direct execution of a script means "run it through bash".
/// POSIX hosts report `PermissionDenied` for a non-executable script. Windows
/// cannot execute a shebang file at all and reports a *different* error
/// (`ERROR_BAD_EXE_FORMAT`, surfaced as `InvalidInput`/`Other` rather than
/// `PermissionDenied`), so checking only `PermissionDenied` silently skipped
/// the bash fallback there.
#[must_use]
pub fn needs_bash_fallback(err: &std::io::Error) -> bool {
    if cfg!(windows) {
        // Windows cannot run shebang scripts; any failure means "use bash".
        true
    } else {
        err.kind() == std::io::ErrorKind::PermissionDenied
    }
}

/// Retries for a transient `ETXTBSY` exec failure (see [`retry_executable_busy`]).
const EXEC_BUSY_RETRIES: u32 = 20;

/// Backoff between `ETXTBSY` retries; the race clears in microseconds, so this
/// only needs to yield the CPU to the writer holding the script open. The
/// combined budget is ~200ms, far longer than the race and short enough not to
/// stall a genuine failure appreciably.
const EXEC_BUSY_BACKOFF_MILLIS: u64 = 10;

/// Whether the error is the transient `ETXTBSY` fork/exec race.
///
/// Executing a script that is momentarily open for writing elsewhere fails with
/// `ETXTBSY`; Rust surfaces that as [`std::io::ErrorKind::ExecutableFileBusy`].
/// It is a race, not a property of the target: a forked child holds every
/// write-descriptor it inherited until its own `execve` completes, so an exec
/// of a just-written script can fail while an unrelated thread is mid-write or
/// mid-spawn.
#[must_use]
pub fn is_executable_busy(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::ExecutableFileBusy
}

/// Runs `attempt`, retrying while it fails with the transient busy condition.
///
/// Every exec of a script this process just wrote needs this: `fs::write`
/// followed immediately by an exec races any other thread that forks in
/// between. Without the retry the failure surfaces as a spurious launch error
/// (or, worse, as a silent fallback to a degraded code path).
pub fn retry_executable_busy<T>(
    mut attempt: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut result = attempt();
    for _ in 0..EXEC_BUSY_RETRIES {
        if !matches!(&result, Err(err) if is_executable_busy(err)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(EXEC_BUSY_BACKOFF_MILLIS));
        result = attempt();
    }
    result
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
