//! An SSH port forward run with the system's `ssh`, so the user's keys, agent
//! and `~/.ssh/config` apply. Gufo has no authentication, and this keeps its
//! port closed to the network.

use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, Command};

pub struct Tunnel {
    child: Child,
    pub local_port: u16,
}

impl Tunnel {
    pub async fn open(
        destination: &str,
        ssh_port: Option<u16>,
        remote_port: u16,
    ) -> Result<Self, String> {
        check_destination(destination)?;
        let local_port = free_port().await?;

        let mut command = Command::new("ssh");
        command
            .args(arguments(destination, ssh_port, local_port, remote_port))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        crate::host_env::restore(command.as_std_mut());
        let mut child = command
            .spawn()
            .map_err(|e| format!("No se pudo ejecutar ssh: {e}"))?;

        // ssh listens on the local port once it has authenticated.
        for _ in 0..150 {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    let _ = pipe.read_to_string(&mut stderr).await;
                }
                return Err(format!("ssh terminó ({status}): {}", stderr.trim()));
            }
            if TcpStream::connect(("127.0.0.1", local_port)).await.is_ok() {
                // Keep reading so that warnings never fill the pipe.
                if let Some(mut pipe) = child.stderr.take() {
                    tauri::async_runtime::spawn(async move {
                        let _ = tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await;
                    });
                }
                return Ok(Self { child, local_port });
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("ssh no abrió el túnel en 15 segundos".into())
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

/// A destination starting with `-` would be read by ssh as an option.
pub fn check_destination(destination: &str) -> Result<(), String> {
    if destination.is_empty()
        || destination.starts_with('-')
        || destination
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("Equipo SSH no válido: usa usuario@equipo o un alias de ~/.ssh/config".into());
    }
    Ok(())
}

fn arguments(destination: &str, ssh_port: Option<u16>, local: u16, remote: u16) -> Vec<String> {
    let mut args: Vec<String> = [
        "-N",
        "-T",
        // No terminal to type into: fail instead of asking for a password.
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=15",
        "-L",
    ]
    .map(String::from)
    .into();
    args.push(format!("127.0.0.1:{local}:127.0.0.1:{remote}"));
    if let Some(port) = ssh_port {
        args.extend(["-p".into(), port.to_string()]);
    }
    args.extend(["--".into(), destination.into()]);
    args
}

async fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| e.to_string())?;
    Ok(listener.local_addr().map_err(|e| e.to_string())?.port())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_option_like_destinations() {
        for bad in ["", "-oProxyCommand=x", "a b", "box\n"] {
            assert!(check_destination(bad).is_err(), "{bad:?}");
        }
        assert!(check_destination("me@box.lan").is_ok());
    }

    #[test]
    fn builds_the_forward() {
        let args = arguments("me@box", Some(2222), 5000, 8080);
        assert!(args.contains(&"127.0.0.1:5000:127.0.0.1:8080".to_string()));
        assert_eq!(args[args.len() - 4..], ["-p", "2222", "--", "me@box"]);
    }
}
