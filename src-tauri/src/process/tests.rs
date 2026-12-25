use super::*;

fn invocation(argv: &[String]) -> Invocation {
    Invocation {
        argv: argv.to_vec(),
        env: Vec::new(),
    }
}

fn config(extra_args: &str) -> LaunchConfig {
    LaunchConfig {
        runtime: Default::default(),
        image: String::new(),
        modality: "llm".into(),
        program: "gufo".into(),
        model: "qwen".into(),
        served_name: String::new(),
        port: 9000,
        extra_args: extra_args.into(),
        models_dir: String::new(),
        extensions_dir: String::new(),
    }
}

#[test]
fn builds_the_serve_command() {
    let argv = serve_arguments(&config("--sessions 2")).unwrap();
    assert_eq!(
        argv.join(" "),
        "gufo serve --host 127.0.0.1 --port 9000 llm --model qwen --sessions 2"
    );
}

#[test]
fn splits_quoted_options() {
    assert_eq!(
        split_arguments(r#" --cache-disk "C:\my cache" --x '' "#).unwrap(),
        ["--cache-disk", r"C:\my cache", "--x", ""]
    );
    assert!(split_arguments("--x 'open").is_err());
}

#[test]
fn refuses_an_empty_model() {
    let mut empty = config("");
    empty.model = "  ".into();
    assert!(serve_arguments(&empty).is_err());
}

#[cfg(unix)]
mod unix {
    use super::*;

    fn shell(script: &str) -> Process {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdin(Stdio::null());
        Process::spawn(command, false, "$ test".into(), None).unwrap()
    }

    async fn wait_until_exited(process: &Process) -> LogBatch {
        for _ in 0..200 {
            let batch = process.logs(0);
            if !batch.running {
                return batch;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("still running");
    }

    #[tokio::test]
    async fn collects_both_streams_and_the_exit_code() {
        let process = shell("echo out; echo err >&2; exit 3");
        let batch = wait_until_exited(&process).await;
        assert!(batch.lines.contains(&"out".to_string()));
        assert!(batch.lines.contains(&"err".to_string()));
        assert!(batch.exit.unwrap().contains("error"));
        assert!(process.logs(batch.next).lines.is_empty());
    }

    #[tokio::test]
    async fn runs_the_cleanup_once_the_process_ends() {
        let mark = std::env::temp_dir().join(format!("gufo-cleanup-{}", std::process::id()));
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 60"]).stdin(Stdio::null());
        let mut cleanup = Command::new("touch");
        cleanup.arg(&mark);
        let mut process = Process::spawn(command, false, "$ test".into(), Some(cleanup)).unwrap();
        process.request_stop().await;
        assert!(mark.exists());
        std::fs::remove_file(mark).unwrap();
    }

    #[tokio::test]
    async fn stops_the_whole_group() {
        let mut process = shell("sleep 60 & echo $!; wait");
        let pid = loop {
            if let Some(line) = process.logs(0).lines.get(1) {
                break line.parse::<i32>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        process.request_stop().await;
        assert_eq!(process.logs(0).exit.as_deref(), Some("Detenido"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        // The grandchild is gone, or a zombie waiting for init.
        let state = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        assert!(state.is_empty() || state.contains(") Z "), "{state}");
    }

    /// The remote command, run by a local shell as sshd would.
    #[tokio::test]
    async fn remote_supervisor_stops_the_server_when_stdin_closes() {
        let argv = ["sh", "-c", "echo \"it's up: $0\"; exec sleep 60", "a b"].map(String::from);
        let remote = ssh_arguments("box", None, &invocation(&argv))
            .pop()
            .unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", &remote]).stdin(Stdio::piped());
        let mut process = Process::spawn(command, true, "$ test".into(), None).unwrap();
        for _ in 0..200 {
            if process.logs(0).lines.len() > 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(process.logs(0).lines[1], "it's up: a b");
        tokio::time::timeout(Duration::from_secs(5), process.request_stop())
            .await
            .expect("the server did not stop");
    }

    #[tokio::test]
    async fn remote_supervisor_reports_a_server_that_fails() {
        let argv = ["sh", "-c", "exit 7"].map(String::from);
        let remote = ssh_arguments("box", None, &invocation(&argv))
            .pop()
            .unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", &remote]).stdin(Stdio::piped());
        let process = Process::spawn(command, true, "$ test".into(), None).unwrap();
        assert!(
            wait_until_exited(&process)
                .await
                .exit
                .unwrap()
                .contains('7')
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn query_returns_stdout_and_the_environment_over_the_supervisor() {
    // The remote command line, run by a local shell as sshd would: stdin stays
    // open, or the supervisor ends the command.
    let remote = Invocation {
        argv: ["sh", "-c", "sleep 0.2; echo \"$GUFO_MODELS_DIR\""]
            .map(String::from)
            .into(),
        env: vec![("GUFO_MODELS_DIR".into(), "/a b".into())],
    };
    let line = ssh_arguments("box", None, &remote).pop().unwrap();
    let mut sshd = Command::new("sh");
    sshd.args(["-c", &line]).stdin(Stdio::piped());
    assert_eq!(output_of(sshd).await.unwrap(), "/a b\n");

    let failing = invocation(&["sh", "-c", "echo nope >&2; exit 2"].map(String::from));
    let error = query(&Target::Local, &failing).await.unwrap_err();
    assert!(error.contains("nope"));
}

#[test]
fn the_remote_home_is_left_to_the_remote_shell() {
    let argv = ["~/bin/x".into(), "~/y".into()];
    let line = ssh_arguments("box", None, &invocation(&argv))
        .pop()
        .unwrap();
    assert!(line.ends_with(r#""$HOME"/'bin/x' '~/y'"#), "{line}");
}

#[test]
fn serves_other_modalities() {
    let mut launch = config("");
    launch.modality = "tts".into();
    let argv = serve_arguments(&launch).unwrap();
    assert_eq!(argv[6..], ["tts", "--model", "qwen"]);
    launch.modality = "--help".into();
    assert!(serve_arguments(&launch).is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn runs_a_cosmopolitan_executable_through_the_shell() {
    use std::os::unix::fs::PermissionsExt;

    // Like one: a shell script behind the header, with no `#!` for the kernel.
    let file = std::env::temp_dir().join(format!("gufo-ape-{}", std::process::id()));
    std::fs::write(&file, "MZqFpD='x'\necho \"ran $1\"\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let invocation = Invocation {
        argv: vec![file.display().to_string(), "doctor".into()],
        env: Vec::new(),
    };
    let said = query(&Target::Local, &invocation).await;
    std::fs::remove_file(&file).unwrap();
    assert_eq!(said.unwrap(), "ran doctor\n");
}
