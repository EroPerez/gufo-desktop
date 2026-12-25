//! Turns what the interface asks for into `gufo` or `strix-serve` commands.
//! Only the actions listed here can be run, and every value in them is checked.

use serde::Deserialize;

use crate::process::{Invocation, split_arguments};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Gufo,
    Strix,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backend {
    pub kind: Kind,
    /// Path to `gufo` or to `strix-serve`, matching `kind`.
    pub program: String,
    /// Empty keeps the default. strix-serve sets its own.
    pub models_dir: String,
    pub extensions_dir: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Listing {
    Models,
    Extensions,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    ModelInstall {
        id: String,
    },
    ModelRemove {
        id: String,
    },
    ModelVerify {
        id: String,
    },
    ModelUpdate,
    /// `confirmed` passes `--yes`, which unreviewed sources need.
    ExtensionInstall {
        source: String,
        confirmed: bool,
    },
    ExtensionUpdate,
    ExtensionRemove {
        name: String,
    },
    Diagnose,
    /// strix-serve only, from here on.
    Up {
        model: String,
        context: String,
        halogen: bool,
        force: bool,
    },
    Down,
    Add {
        modality: String,
        model: String,
        context: String,
    },
    Remove {
        modality: String,
        model: String,
    },
    StackLogs {
        name: String,
    },
    /// A subcommand that takes nothing.
    Stack {
        command: StackCommand,
    },
    Switch {
        setting: Setting,
        on: bool,
    },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StackCommand {
    Status,
    Ps,
    Metrics,
    Update,
    Profiles,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Setting {
    Chat,
    Lan,
    Autostart,
    Litellm,
    Webui,
    Db,
}

const MODALITIES: [&str; 11] = [
    "llm",
    "asr",
    "tts",
    "embedding",
    "rerank",
    "image",
    "video",
    "decision",
    "audio-generation",
    "frame-postprocess",
    "object-generation",
];

/// A value that becomes one argument. strix-serve builds shell lines around its
/// arguments with single quotes and does not escape them, so those are refused.
fn value(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty()
        || input.starts_with('-')
        || input.chars().any(|c| c == '\'' || c.is_control())
    {
        return Err(format!("Valor no válido: «{input}»"));
    }
    Ok(input.into())
}

/// `32768`, `32k` or `1m`.
fn context(input: &str) -> Result<String, String> {
    let digits = input.trim().trim_end_matches(['k', 'm', 'K', 'M']);
    if digits.is_empty() || digits.len() + 1 < input.trim().len() {
        return Err("Contexto no válido: usa 32768, 32k o 1m".into());
    }
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err("Contexto no válido: usa 32768, 32k o 1m".into());
    }
    Ok(input.trim().into())
}

fn modality(input: &str) -> Result<&str, String> {
    MODALITIES
        .into_iter()
        .find(|m| *m == input)
        .ok_or_else(|| format!("Modalidad desconocida: {input}"))
}

pub fn environment(models_dir: &str, extensions_dir: &str) -> Vec<(String, String)> {
    [
        ("GUFO_MODELS_DIR", models_dir),
        ("GUFO_EXTENSIONS_DIR", extensions_dir),
    ]
    .into_iter()
    .filter(|(_, v)| !v.trim().is_empty())
    .map(|(k, v)| (k.to_string(), v.trim().to_string()))
    .collect()
}

impl Backend {
    fn invocation(&self, arguments: Vec<String>) -> Result<Invocation, String> {
        let program = self.program.trim();
        if program.is_empty() {
            return Err("Indica el ejecutable en Ajustes".into());
        }
        let mut argv = vec![program.to_string()];
        argv.extend(arguments);
        let env = match self.kind {
            Kind::Gufo => environment(&self.models_dir, &self.extensions_dir),
            Kind::Strix => Vec::new(),
        };
        Ok(Invocation { argv, env })
    }

    /// A `gufo` subcommand, which strix-serve runs inside its container.
    fn gufo(&self, arguments: &[&str]) -> Result<Invocation, String> {
        let prefix = (self.kind == Kind::Strix).then_some("gufo");
        let argv = prefix.into_iter().chain(arguments.iter().copied());
        self.invocation(argv.map(String::from).collect())
    }

    fn strix(&self, arguments: Vec<String>) -> Result<Invocation, String> {
        if self.kind != Kind::Strix {
            return Err("Esta acción es de strix-serve".into());
        }
        self.invocation(arguments)
    }
}

pub fn listing(backend: &Backend, listing: Listing) -> Result<Invocation, String> {
    match listing {
        Listing::Models => backend.gufo(&["model", "list", "--json", "--registry"]),
        Listing::Extensions => backend.gufo(&["extension", "list", "--json"]),
    }
}

pub fn action(backend: &Backend, action: &Action) -> Result<Invocation, String> {
    let strings = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    match action {
        Action::ModelInstall { id } => backend.gufo(&["model", "install", &value(id)?]),
        // strix-serve's own command refuses to delete a model in use.
        Action::ModelRemove { id } if backend.kind == Kind::Strix => {
            backend.strix(strings(&["rm", &value(id)?]))
        }
        Action::ModelRemove { id } => backend.gufo(&["model", "remove", &value(id)?]),
        Action::ModelVerify { id } => backend.gufo(&["model", "verify", &value(id)?]),
        Action::ModelUpdate => backend.gufo(&["model", "update"]),
        Action::ExtensionInstall { source, confirmed } => {
            let source = value(source)?;
            let mut arguments = vec!["extension", "install", &source];
            if *confirmed {
                arguments.push("--yes");
            }
            backend.gufo(&arguments)
        }
        Action::ExtensionUpdate => backend.gufo(&["extension", "update"]),
        Action::ExtensionRemove { name } => backend.gufo(&["extension", "remove", &value(name)?]),
        Action::Diagnose => match backend.kind {
            Kind::Gufo => backend.gufo(&["diagnose"]),
            // strix-serve's own check also looks at podman, ports and memory.
            Kind::Strix => backend.strix(strings(&["doctor"])),
        },
        Action::Up {
            model,
            context: ctx,
            halogen,
            force,
        } => {
            let mut arguments = strings(&["up", if *halogen { "--halogen" } else { "--gufo" }]);
            if !model.trim().is_empty() {
                let model = value(model)?;
                if *halogen || ctx.trim().is_empty() {
                    arguments.push(model);
                } else {
                    arguments.push(format!("{model}:{}", context(ctx)?));
                }
            } else if !*halogen {
                // Without a model, `up --gufo` opens a menu nobody can answer.
                return Err("Elige un modelo".into());
            }
            if *halogen && !ctx.trim().is_empty() {
                arguments.extend(["--ctx".into(), context(ctx)?]);
            }
            if *force {
                arguments.push("--force".into());
            }
            backend.strix(arguments)
        }
        Action::Down => backend.strix(strings(&["down"])),
        Action::Add {
            modality: m,
            model,
            context: ctx,
        } => {
            let mut arguments = strings(&["add", modality(m)?]);
            arguments.push(value(model)?);
            if !ctx.trim().is_empty() {
                arguments.push(context(ctx)?);
            }
            backend.strix(arguments)
        }
        Action::Remove { modality: m, model } => {
            let mut arguments = strings(&["remove", modality(m)?]);
            arguments.push(value(model)?);
            backend.strix(arguments)
        }
        Action::StackLogs { name } => {
            let mut arguments = strings(&["logs"]);
            if !name.trim().is_empty() {
                let names = split_arguments(name)?;
                let [name] = names.as_slice() else {
                    return Err("Indica un solo servicio".into());
                };
                arguments.push(value(name)?);
            }
            backend.strix(arguments)
        }
        Action::Stack { command } => backend.strix(strings(match command {
            StackCommand::Status => &["status"],
            StackCommand::Ps => &["ps"],
            StackCommand::Metrics => &["metrics"],
            StackCommand::Update => &["update"],
            StackCommand::Profiles => &["profiles", "list"],
        })),
        Action::Switch { setting, on } => {
            let state = if *on { "on" } else { "off" };
            backend.strix(strings(&match setting {
                Setting::Chat => vec!["chat", state],
                Setting::Lan => vec!["lan", state],
                Setting::Autostart => vec!["autostart", state],
                Setting::Litellm => vec!["component", "litellm", state],
                Setting::Webui => vec!["component", "webui", state],
                Setting::Db => vec!["component", "db", state],
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backend(kind: Kind) -> Backend {
        Backend {
            kind,
            program: "x".into(),
            models_dir: "/models".into(),
            extensions_dir: " ".into(),
        }
    }

    fn line(kind: Kind, json: &str) -> Result<String, String> {
        let action_: Action = serde_json::from_str(json).unwrap();
        action(&backend(kind), &action_).map(|i| i.argv.join(" "))
    }

    #[test]
    fn strix_runs_gufo_commands_in_its_container() {
        let remove = r#"{"type":"modelRemove","id":"qwen"}"#;
        assert_eq!(line(Kind::Strix, remove).unwrap(), "x rm qwen");
        let install = r#"{"type":"modelInstall","id":"qwen"}"#;
        assert_eq!(line(Kind::Gufo, install).unwrap(), "x model install qwen");
        assert_eq!(
            line(Kind::Strix, install).unwrap(),
            "x gufo model install qwen"
        );
        assert_eq!(
            listing(&backend(Kind::Gufo), Listing::Models).unwrap().env,
            [("GUFO_MODELS_DIR".to_string(), "/models".to_string())]
        );
        assert!(
            listing(&backend(Kind::Strix), Listing::Models)
                .unwrap()
                .env
                .is_empty()
        );
    }

    #[test]
    fn refuses_values_that_read_as_options_or_break_quoting() {
        for bad in ["", "--delete", "a'; rm -rf ~; '", "a\nb"] {
            let json = serde_json::json!({ "type": "modelRemove", "id": bad }).to_string();
            assert!(line(Kind::Gufo, &json).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_a_confirmed_install_passes_yes() {
        let json = r#"{"type":"extensionInstall","source":"./mine","confirmed":false}"#;
        assert_eq!(
            line(Kind::Gufo, json).unwrap(),
            "x extension install ./mine"
        );
        let json = r#"{"type":"extensionInstall","source":"./mine","confirmed":true}"#;
        assert_eq!(
            line(Kind::Gufo, json).unwrap(),
            "x extension install ./mine --yes"
        );
    }

    #[test]
    fn builds_stack_commands() {
        let up = r#"{"type":"up","model":"qwen","context":"64k","halogen":false,"force":true}"#;
        assert_eq!(
            line(Kind::Strix, up).unwrap(),
            "x up --gufo qwen:64k --force"
        );
        assert!(line(Kind::Gufo, up).is_err());
        let menu = r#"{"type":"up","model":"","context":"","halogen":false,"force":false}"#;
        assert!(line(Kind::Strix, menu).is_err());
        let add = r#"{"type":"add","modality":"asr","model":"qwen3-asr","context":""}"#;
        assert_eq!(line(Kind::Strix, add).unwrap(), "x add asr qwen3-asr");
        let chat = r#"{"type":"switch","setting":"webui","on":false}"#;
        assert_eq!(line(Kind::Strix, chat).unwrap(), "x component webui off");
        let diagnose = r#"{"type":"diagnose"}"#;
        assert_eq!(line(Kind::Strix, diagnose).unwrap(), "x doctor");
        assert!(context("12x").is_err() && context("k").is_err() && context("1mm").is_err());
    }
}
