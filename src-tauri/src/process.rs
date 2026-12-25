//! The `gufo serve` process the app starts, here or over SSH, and its log.

use std::collections::VecDeque;
use std::future::Future;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, watch};

use crate::tunnel::check_destination;

const LOG_LINES: usize = 2000;
/// Time gufo has to close after being asked to, before it is killed.
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs the server on the remote machine and ends it when our end of stdin
/// closes: on stop, when the app exits and when the connection drops. Killing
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

#[derive(Debug, Deserialize)]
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
    /// `gufo`, a full path to it, or a script that runs it in a container.
    pub program: String,
    pub model: String,
    pub served_name: String,
    pub port: u16,
    /// More `gufo serve llm` options, as typed.
    pub extra_args: String,
}

#[derive(Debug, Default, Serialize)]
pub struct LogBatch {
    pub lines: Vec<String>,
    /// Pass back as `after` to get what follows.
    pub next: u64,
    pub running: bool,
    /// How the last run ended.
    pub exit: Option<String>,
}

#[derive(Default)]
struct Log {
    lines: VecDeque<String>,
    /// Lines pushed since the start, including those already dropped.
    total: u64,
    exit: Option<String>,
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

pub struct ServerProcess {
    log: Arc<Mutex<Log>>,
    stop: Option<oneshot::Sender<()>>,
    done: watch::Receiver<bool>,
    /// Numbers lines across restarts, so the frontend never mixes two runs.
    base: u64,
}

impl ServerProcess {
    pub fn start(target: &Target, config: &LaunchConfig) -> Result<Self, String> {
        let argv = gufo_arguments(config)?;
        let (command, remote) = match target {
            Target::Local => {
                let mut command = Command::new(&argv[0]);
                command.args(&argv[1..]).stdin(Stdio::null());
                (command, false)
            }
            Target::Ssh {
                destination,
                ssh_port,
            } => {
                check_destination(destination)?;
                let mut command = Command::new("ssh");
                command
                    .args(ssh_arguments(destination, *ssh_port, &argv))
                    .stdin(Stdio::piped());
                (command, true)
            }
        };
        let shown = argv
            .iter()
            .map(|a| sh_quote_if_needed(a))
            .collect::<Vec<_>>();
        Self::spawn(command, remote, format!("$ {}", shown.join(" ")))
    }

    fn spawn(mut command: Command, remote: bool, first_line: String) -> Result<Self, String> {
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
            let exit = supervise(child, stdin, remote, stop_requested).await;
            // A grandchild may keep a pipe open: don't wait for it forever.
            for reader in readers {
                let _ = tokio::time::timeout(Duration::from_secs(1), reader).await;
            }
            shared.lock().unwrap().exit = Some(exit);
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

    /// Asks the server to end. The future completes once it has.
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
) -> String {
    tokio::select! {
        status = child.wait() => match status {
            Ok(status) if status.success() => "El servidor terminó".into(),
            Ok(status) => format!("El servidor terminó con error ({status})"),
            Err(e) => e.to_string(),
        },
        _ = stop_requested => {
            if remote {
                // The remote supervisor sees the end of stdin and stops gufo.
                drop(stdin);
            } else {
                terminate(&mut child).await;
            }
            // The remote side needs its own timeout first.
            if tokio::time::timeout(STOP_TIMEOUT + Duration::from_secs(5), child.wait()).await.is_err() {
                kill(&mut child).await;
                return "Servidor detenido a la fuerza".into();
            }
            "Servidor detenido".into()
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

fn gufo_arguments(config: &LaunchConfig) -> Result<Vec<String>, String> {
    let program = config.program.trim();
    let model = config.model.trim();
    if program.is_empty() || model.is_empty() {
        return Err("Indica el ejecutable de gufo y el modelo".into());
    }
    let mut argv: Vec<String> = [program, "serve", "--host", "127.0.0.1", "--port"]
        .map(String::from)
        .into();
    argv.push(config.port.to_string());
    argv.extend(["llm".into(), "--model".into(), model.into()]);
    let name = config.served_name.trim();
    if !name.is_empty() {
        argv.extend(["--served-model-name".into(), name.into()]);
    }
    argv.extend(split_arguments(&config.extra_args)?);
    Ok(argv)
}

/// Splits on spaces, keeping quoted text together. Backslashes are literal, so
/// Windows paths survive.
fn split_arguments(input: &str) -> Result<Vec<String>, String> {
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

fn sh_quote_if_needed(argument: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./=:".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        argument.into()
    } else {
        sh_quote(argument)
    }
}

fn ssh_arguments(destination: &str, ssh_port: Option<u16>, argv: &[String]) -> Vec<String> {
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
    // ssh hands one string to the remote shell, so every word is quoted.
    let words: Vec<String> = argv.iter().map(|a| sh_quote(a)).collect();
    let remote = format!(
        "exec sh -c {} gufo-desktop {}",
        sh_quote(REMOTE_SUPERVISOR),
        words.join(" ")
    );
    args.extend(["--".into(), destination.into(), remote]);
    args
}

#[cfg(test)]
mod tests;
