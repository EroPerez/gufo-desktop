//! Processes the app runs, here or over SSH: the server, and one-off commands.

use std::collections::VecDeque;
use std::future::Future;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, watch};

use crate::container::Runtime;
use crate::tunnel::check_destination;

const LOG_LINES: usize = 2000;
/// Time gufo has to close after being asked to, before it is killed.
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a command that only reads may take. A first `strix-serve` call may
/// have to pull a container image.
const QUERY_TIMEOUT: Duration = Duration::from_secs(180);

/// Runs a command on the remote machine and ends it when our end of stdin
/// closes: on cancel, when the app exits and when the connection drops. Killing
/// the local `ssh` alone would leave the server running there.
const REMOTE_SUPERVISOR: &str = r#"exec 3<&0
"$@" </dev/null 3<&- &
server=$!
( cat <&3; kill -TERM "$server"; sleep 10; kill -KILL "$server" ) >/dev/null 2>&1 &
watcher=$!
wait "$server"
code=$?
kill "$watcher" 2>/dev/null
exit "$code""#;

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Target {
    Local,
    Ssh {
        destination: String,
        ssh_port: Option<u16>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchConfig {
    /// How `gufo` runs, and the image when it runs in a container.
    #[serde(default)]
    pub runtime: Runtime,
    #[serde(default)]
    pub image: String,
    /// Which `gufo serve <modality>` to run.
    pub modality: String,
    /// `gufo`, a full path to it, or a script that runs it in a container.
    pub program: String,
    pub model: String,
    pub served_name: String,
    pub port: u16,
    /// More options of the modality, as typed.
    pub extra_args: String,
    /// Empty keeps gufo's default.
    pub models_dir: String,
    pub extensions_dir: String,
}

#[derive(Debug, Default, Serialize)]
pub struct LogBatch {
    pub lines: Vec<String>,
    /// Pass back as `after` to get what follows.
    pub next: u64,
    pub running: bool,
    /// How the last run ended.
    pub exit: Option<String>,
    /// Whether it ended well.
    pub ok: bool,
}

#[derive(Default)]
struct Log {
    lines: VecDeque<String>,
    /// Lines pushed since the start, including those already dropped.
    total: u64,
    exit: Option<String>,
    ok: bool,
}

impl Log {
    fn push(&mut self, line: String) {
        if self.lines.len() == LOG_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        self.total += 1;
    }
}

pub struct Process {
    log: Arc<Mutex<Log>>,
    stop: Option<oneshot::Sender<()>>,
    done: watch::Receiver<bool>,
    /// Numbers lines across restarts, so the frontend never mixes two runs.
    base: u64,
}

/// A command line and the environment it needs, wherever it runs.
#[derive(Debug, PartialEq)]
pub struct Invocation {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Invocation {
    /// The command to spawn, and whether it is the remote supervisor.
    fn command(&self, target: &Target) -> Result<(Command, bool), String> {
        Ok(match target {
            Target::Local => {
                let mut command = local_program(&expand_home(&self.argv[0]));
                command
                    .args(&self.argv[1..])
                    .envs(self.env.iter().cloned())
                    .stdin(Stdio::null());
                (command, false)
            }
            Target::Ssh {
                destination,
                ssh_port,
            } => {
                check_destination(destination)?;
                let mut command = Command::new("ssh");
                command
                    .args(ssh_arguments(destination, *ssh_port, self))
                    .stdin(Stdio::piped());
                (command, true)
            }
        })
    }

    fn shown(&self) -> String {
        let words: Vec<String> = self.argv.iter().map(|a| sh_quote_if_needed(a)).collect();
        format!("$ {}", words.join(" "))
    }
}

/// Runs a command to the end and returns what it wrote to stdout.
pub async fn query(target: &Target, invocation: &Invocation) -> Result<String, String> {
    let (command, _) = invocation.command(target)?;
    output_of(command).await
}

/// Like [`query`], with `input` on the command's stdin: for contents that must
/// not show in the process list. Closing stdin is what ends the data, so the
/// remote side runs without the supervisor, and the command must finish alone.
pub async fn query_with_input(
    target: &Target,
    invocation: &Invocation,
    input: Vec<u8>,
) -> Result<String, String> {
    let command = match target {
        Target::Local => invocation.command(target)?.0,
        Target::Ssh {
            destination,
            ssh_port,
        } => {
            check_destination(destination)?;
            let mut command = Command::new("ssh");
            command.args(ssh_options(destination, *ssh_port));
            command.arg(format!("exec {}", remote_words(invocation)));
            command
        }
    };
    run(command, Some(input)).await
}

async fn output_of(command: Command) -> Result<String, String> {
    run(command, None).await
}

async fn run(mut command: Command, input: Option<Vec<u8>>) -> Result<String, String> {
    command
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    let program = command
        .as_std()
        .get_program()
        .to_string_lossy()
        .into_owned();
    crate::host_env::restore(command.as_std_mut());
    let mut child = command
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar {program}: {e}"))?;
    let mut stdin = child.stdin.take();
    if let Some(input) = input
        && let Some(mut pipe) = stdin.take()
    {
        // A command that ended early shows it in its status.
        let _ = tokio::time::timeout(QUERY_TIMEOUT, pipe.write_all(&input)).await;
    }
    // Held until the command ends: closing it tells the supervisor to stop.
    let _stdin = stdin;
    let output = tokio::time::timeout(QUERY_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "El comando tardó demasiado")?
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "El comando falló ({}): {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl Process {
    /// `cleanup` runs once the process has ended, however it did.
    pub fn start(
        target: &Target,
        invocation: &Invocation,
        cleanup: Option<Invocation>,
    ) -> Result<Self, String> {
        let (command, remote) = invocation.command(target)?;
        let cleanup = cleanup.map(|c| c.command(target)).transpose()?;
        Self::spawn(command, remote, invocation.shown(), cleanup.map(|c| c.0))
    }

    fn spawn(
        mut command: Command,
        remote: bool,
        first_line: String,
        cleanup: Option<Command>,
    ) -> Result<Self, String> {
        command
            .env("NO_COLOR", "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        // Its own group, so that stopping also reaches what a wrapper script runs.
        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let program = command
            .as_std()
            .get_program()
            .to_string_lossy()
            .into_owned();
        crate::host_env::restore(command.as_std_mut());
        let mut child = command
            .spawn()
            .map_err(|e| format!("No se pudo ejecutar {program}: {e}"))?;

        let base = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64 * 1000);
        let log = Arc::new(Mutex::new(Log::default()));
        log.lock().unwrap().push(first_line);

        let readers = [
            tokio::spawn(collect(child.stdout.take().unwrap(), log.clone())),
            tokio::spawn(collect(child.stderr.take().unwrap(), log.clone())),
        ];
        let stdin = child.stdin.take();
        let (stop, stop_requested) = oneshot::channel();
        let (finished, done) = watch::channel(false);
        let shared = log.clone();
        tokio::spawn(async move {
            let (exit, ok) = supervise(child, stdin, remote, stop_requested).await;
            if let Some(cleanup) = cleanup {
                // Fails when there is nothing left to clean, which is fine.
                let _ = output_of(cleanup).await;
            }
            // A grandchild may keep a pipe open: don't wait for it forever.
            for reader in readers {
                let _ = tokio::time::timeout(Duration::from_secs(1), reader).await;
            }
            {
                let mut log = shared.lock().unwrap();
                log.exit = Some(exit);
                log.ok = ok;
            }
            let _ = finished.send(true);
        });

        Ok(Self {
            log,
            stop: Some(stop),
            done,
            base,
        })
    }

    pub fn is_running(&self) -> bool {
        self.log.lock().unwrap().exit.is_none()
    }

    /// Asks the process to end. The future completes once it has.
    pub fn request_stop(&mut self) -> impl Future<Output = ()> + use<> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let mut done = self.done.clone();
        async move {
            let _ = done.wait_for(|done| *done).await;
        }
    }

    pub fn logs(&self, after: u64) -> LogBatch {
        let log = self.log.lock().unwrap();
        let first = self.base + log.total - log.lines.len() as u64;
        let skip = after.saturating_sub(first) as usize;
        LogBatch {
            lines: log.lines.iter().skip(skip).cloned().collect(),
            next: self.base + log.total,
            running: log.exit.is_none(),
            exit: log.exit.clone(),
            ok: log.ok,
        }
    }
}

async fn collect(pipe: impl AsyncRead + Unpin, log: Arc<Mutex<Log>>) {
    let mut pipe = BufReader::new(pipe);
    let mut line = Vec::new();
    while matches!(pipe.read_until(b'\n', &mut line).await, Ok(n) if n > 0) {
        let text = String::from_utf8_lossy(&line).trim_end().to_string();
        log.lock().unwrap().push(text);
        line.clear();
    }
}

/// Waits for the process to end, ending it if asked to. Says how it ended.
async fn supervise(
    mut child: Child,
    stdin: Option<ChildStdin>,
    remote: bool,
    stop_requested: oneshot::Receiver<()>,
) -> (String, bool) {
    tokio::select! {
        status = child.wait() => match status {
            Ok(status) if status.success() => ("Terminó".into(), true),
            Ok(status) => (format!("Terminó con error ({status})"), false),
            Err(e) => (e.to_string(), false),
        },
        _ = stop_requested => {
            if remote {
                // The remote supervisor sees the end of stdin and stops it.
                drop(stdin);
            } else {
                terminate(&mut child).await;
            }
            // The remote side needs its own timeout first.
            if tokio::time::timeout(STOP_TIMEOUT + Duration::from_secs(5), child.wait()).await.is_err() {
                kill(&mut child).await;
                return ("Detenido a la fuerza".into(), false);
            }
            ("Detenido".into(), false)
        }
    }
}

#[cfg(unix)]
async fn terminate(child: &mut Child) {
    if let Some(id) = child.id() {
        // SAFETY: the child leads its own process group and is not yet reaped.
        unsafe { libc::kill(-(id as i32), libc::SIGTERM) };
        if tokio::time::timeout(STOP_TIMEOUT, child.wait())
            .await
            .is_err()
        {
            kill(child).await;
        }
    }
}

#[cfg(unix)]
async fn kill(child: &mut Child) {
    if let Some(id) = child.id() {
        // SAFETY: as in `terminate`.
        unsafe { libc::kill(-(id as i32), libc::SIGKILL) };
    }
    let _ = child.wait().await;
}

/// Windows has no SIGTERM for a windowless process: end the whole tree.
#[cfg(windows)]
async fn terminate(child: &mut Child) {
    kill(child).await;
}

#[cfg(windows)]
async fn kill(child: &mut Child) {
    if let Some(id) = child.id() {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id.to_string()])
            .creation_flags(0x0800_0000)
            .status()
            .await;
    }
    let _ = child.kill().await;
}

/// What `gufo serve` accepts.
const MODALITIES: &[&str] = &[
    "llm",
    "embedding",
    "asr",
    "tts",
    "image",
    "video",
    "decision",
    "rerank",
    "audio-generation",
    "frame-postprocess",
    "object-generation",
];

pub fn serve_arguments(config: &LaunchConfig) -> Result<Vec<String>, String> {
    let program = config.program.trim();
    let model = config.model.trim();
    if program.is_empty() || model.is_empty() {
        return Err("Indica el ejecutable de gufo y el modelo".into());
    }
    let modality = config.modality.as_str();
    if !MODALITIES.contains(&modality) {
        return Err(format!("gufo no tiene la modalidad «{modality}»"));
    }
    let mut argv: Vec<String> = [program, "serve", "--host", "127.0.0.1", "--port"]
        .map(String::from)
        .into();
    argv.push(config.port.to_string());
    argv.extend([modality.into(), "--model".into(), model.into()]);
    let name = config.served_name.trim();
    if !name.is_empty() {
        argv.extend(["--served-model-name".into(), name.into()]);
    }
    argv.extend(split_arguments(&config.extra_args)?);
    Ok(argv)
}

/// Splits on spaces, keeping quoted text together. Backslashes are literal, so
/// Windows paths survive.
pub fn split_arguments(input: &str) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut quote = None;
    for c in input.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.get_or_insert_default().push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                current.get_or_insert_default();
            }
            None if c.is_whitespace() => arguments.extend(current.take()),
            None => current.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err("Faltan comillas de cierre en las opciones".into());
    }
    arguments.extend(current);
    Ok(arguments)
}

fn sh_quote(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', r"'\''"))
}

pub fn sh_quote_if_needed(argument: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./=:".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        argument.into()
    } else {
        sh_quote(argument)
    }
}

/// strix-serve is built with Cosmopolitan: a shell runs those files, but the
/// kernel refuses to (error 8) unless it was told about them, so they go
/// through `sh`, as they would from a terminal.
#[cfg(unix)]
fn local_program(program: &str) -> Command {
    use std::io::Read;

    let file = if program.contains('/') {
        Some(program.into())
    } else {
        std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|folder| folder.join(program))
                .find(|file| file.is_file())
        })
    };
    let Some(file) = file else {
        return Command::new(program);
    };
    let mut magic = [0; 6];
    let read = std::fs::File::open(&file).and_then(|mut f| f.read_exact(&mut magic));
    if read.is_ok() && matches!(&magic, b"MZqFpD" | b"jartsr") {
        let mut command = Command::new("/bin/sh");
        command.arg(file);
        command
    } else {
        Command::new(program)
    }
}

#[cfg(not(unix))]
fn local_program(program: &str) -> Command {
    Command::new(program)
}

/// A leading `~/` is the home directory, as in a shell.
fn expand_home(program: &str) -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE"));
    match (program.strip_prefix("~/"), home) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => program.into(),
    }
}

/// The `ssh` arguments before the command.
fn ssh_options(destination: &str, ssh_port: Option<u16>) -> Vec<String> {
    let mut args: Vec<String> = [
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=15",
    ]
    .map(String::from)
    .into();
    if let Some(port) = ssh_port {
        args.extend(["-p".into(), port.to_string()]);
    }
    args.extend(["--".into(), destination.into()]);
    args
}

/// The invocation as one string for the remote shell, every word quoted. The
/// remote home is the one part that shell has to expand.
fn remote_words(invocation: &Invocation) -> String {
    let mut words = Vec::new();
    if !invocation.env.is_empty() {
        words.push("env".into());
        let env = invocation.env.iter();
        words.extend(env.map(|(k, v)| format!("{k}={}", sh_quote(v))));
    }
    let argv = invocation.argv.iter().enumerate();
    words.extend(argv.map(|(i, a)| match a.strip_prefix("~/") {
        Some(rest) if i == 0 => format!("\"$HOME\"/{}", sh_quote(rest)),
        _ => sh_quote(a),
    }));
    words.join(" ")
}

fn ssh_arguments(destination: &str, ssh_port: Option<u16>, invocation: &Invocation) -> Vec<String> {
    let mut args = ssh_options(destination, ssh_port);
    args.push(format!(
        "exec sh -c {} gufo-desktop {}",
        sh_quote(REMOTE_SUPERVISOR),
        remote_words(invocation)
    ));
    args
}

#[cfg(test)]
mod tests;
