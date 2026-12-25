//! Runs `gufo` inside its official image with Podman or Docker, on this machine.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::process::Invocation;

pub const DEFAULT_IMAGE: &str = "ghcr.io/gufo-org/toolboxes/gufo-runtime:latest";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    /// The `gufo` installed on the machine.
    #[default]
    Native,
    Podman,
    Docker,
}

impl Runtime {
    pub fn program(self) -> &'static str {
        match self {
            Runtime::Native => "",
            Runtime::Podman => "podman",
            Runtime::Docker => "docker",
        }
    }
}

/// What the command line depends on in this machine.
#[derive(Debug, Default)]
pub struct Host {
    pub home: String,
    pub uid: u32,
    pub gid: u32,
    /// Rootless Docker, where the container's root is already the user.
    pub rootless: bool,
    /// The GPU and NPU devices that exist.
    pub devices: Vec<String>,
    /// The groups that own them, which Docker has to be given by number.
    pub groups: Vec<u32>,
}

impl Host {
    #[cfg(target_os = "linux")]
    pub fn probe(runtime: Runtime) -> Result<Self, String> {
        use std::os::unix::fs::MetadataExt;

        let devices: Vec<String> = ["/dev/kfd", "/dev/dri", "/dev/accel/accel0"]
            .into_iter()
            .filter(|d| Path::new(d).exists())
            .map(String::from)
            .collect();
        let nodes = std::fs::read_dir("/dev/dri")
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .chain(["/dev/kfd".into(), "/dev/accel/accel0".into()]);
        let mut groups: Vec<u32> = nodes
            .filter_map(|node| node.metadata().ok().map(|m| m.gid()))
            .collect();
        groups.sort_unstable();
        groups.dedup();
        let rootless = runtime == Runtime::Docker && {
            let mut info = std::process::Command::new("docker");
            info.args(["info", "--format", "{{.SecurityOptions}}"]);
            crate::host_env::restore(&mut info);
            info.output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("rootless"))
        };
        Ok(Self {
            home: std::env::var("HOME").map_err(|_| "No encuentro tu carpeta personal")?,
            // SAFETY: these calls cannot fail.
            uid: unsafe { libc::getuid() },
            gid: unsafe { libc::getgid() },
            rootless,
            devices,
            groups,
        })
    }

    #[cfg(not(target_os = "linux"))]
    pub fn probe(_runtime: Runtime) -> Result<Self, String> {
        Err("Podman y Docker con la GPU de AMD solo funcionan en Linux".into())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Container<'a> {
    pub runtime: Runtime,
    /// Empty uses the official image.
    pub image: &'a str,
    pub models_dir: &'a str,
    pub extensions_dir: &'a str,
}

impl Container<'_> {
    pub fn image(&self) -> Result<String, String> {
        let image = self.image.trim();
        if image.is_empty() {
            return Ok(DEFAULT_IMAGE.into());
        }
        if image.starts_with('-') || image.chars().any(char::is_whitespace) {
            return Err(format!("Imagen no válida: «{image}»"));
        }
        Ok(image.into())
    }

    /// The host folders for models and extensions: the ones an installed gufo
    /// would use, unless others are set.
    pub fn folders(&self, host: &Host) -> [String; 2] {
        [
            (self.models_dir, "models"),
            (self.extensions_dir, "extensions"),
        ]
        .map(|(set, name)| match set.trim() {
            "" => format!("{}/.local/share/gufo/{name}", host.home),
            set => expand(set, &host.home),
        })
    }

    /// `gufo <arguments>` in a container. A `name` lets it be removed later, and
    /// allows the image to be downloaded; `port` publishes the server there.
    pub fn run(
        &self,
        host: &Host,
        name: Option<&str>,
        port: Option<u16>,
        arguments: &[String],
    ) -> Result<Invocation, String> {
        let mut argv: Vec<String> = [self.runtime.program(), "run", "--rm"]
            .map(String::from)
            .into();
        let mut push = |words: &[&str]| argv.extend(words.iter().map(|w| w.to_string()));
        match name {
            Some(name) => push(&["--name", name]),
            // A list must not sit waiting for a download nobody sees.
            None => push(&["--pull=never"]),
        }
        if let Some(port) = port {
            push(&["-p", &format!("127.0.0.1:{port}:8080")]);
        }
        for device in &host.devices {
            push(&["--device", device]);
        }
        push(&["--ulimit", "memlock=-1:-1"]);
        if self.runtime == Runtime::Podman {
            push(&["--userns=keep-id:uid=1000,gid=1000"]);
            push(&["--group-add", "keep-groups"]);
        } else {
            let user = if host.rootless {
                "0:0".to_string()
            } else {
                format!("{}:{}", host.uid, host.gid)
            };
            push(&["--user", &user, "-e", "HOME=/tmp"]);
            for group in &host.groups {
                push(&["--group-add", &group.to_string()]);
            }
        }
        let [models, extensions] = self.folders(host);
        push(&["-e", "GUFO_MODELS_DIR=/models"]);
        push(&["-e", "GUFO_EXTENSIONS_DIR=/extensions"]);
        push(&["-v", &format!("{models}:/models:z")]);
        push(&["-v", &format!("{extensions}:/extensions:z")]);

        // Files and folders named by path are mounted where gufo expects them.
        let arguments: Vec<String> = arguments.iter().map(|a| expand(a, &host.home)).collect();
        for path in arguments.iter().filter(|a| mountable(a, &host.home)) {
            push(&["-v", &format!("{path}:{path}:ro,z")]);
        }
        argv.extend([self.image()?, "gufo".into()]);
        argv.extend(arguments);
        Ok(Invocation {
            argv,
            env: Vec::new(),
        })
    }

    pub fn pull(&self) -> Result<Invocation, String> {
        Ok(Invocation {
            argv: vec![self.runtime.program().into(), "pull".into(), self.image()?],
            env: Vec::new(),
        })
    }

    /// Removes a container left behind: killing the client does not stop it.
    pub fn remove(&self, name: &str) -> Invocation {
        Invocation {
            argv: [self.runtime.program(), "rm", "-f", name]
                .map(String::from)
                .into(),
            env: Vec::new(),
        }
    }
}

fn expand(path: &str, home: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => format!("{home}/{rest}"),
        None => path.into(),
    }
}

/// An existing path worth sharing. Never `/` or the whole home folder, which
/// SELinux would relabel.
fn mountable(argument: &str, home: &str) -> bool {
    let path = PathBuf::from(argument);
    path.is_absolute()
        && path.exists()
        && !argument.contains(':')
        && path.parent().is_some()
        && path != Path::new(home)
}

#[cfg(test)]
mod tests;
