use super::*;

fn config(extra_args: &str) -> LaunchConfig {
    LaunchConfig {
        program: "gufo".into(),
        model: "qwen".into(),
        served_name: String::new(),
        port: 9000,
        extra_args: extra_args.into(),
    }
}

#[test]
fn builds_the_serve_command() {
    let argv = gufo_arguments(&config("--sessions 2")).unwrap();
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
    assert!(gufo_arguments(&empty).is_err());
}

#[cfg(unix)]
mod unix {
    use super::*;

    fn shell(script: &str) -> ServerProcess {
        let mut command = Command::new("sh");
        command.args(["-c", script]).stdin(Stdio::null());
        ServerProcess::spawn(command, false, "$ test".into()).unwrap()
    }

    async fn wait_until_exited(process: &ServerProcess) -> LogBatch {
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
    async fn stops_the_whole_group() {
        let mut process = shell("sleep 60 & echo $!; wait");
        let pid = loop {
            if let Some(line) = process.logs(0).lines.get(1) {
                break line.parse::<i32>().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        process.request_stop().await;
        assert_eq!(process.logs(0).exit.as_deref(), Some("Servidor detenido"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        // The grandchild is gone, or a zombie waiting for init.
        let state = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        assert!(state.is_empty() || state.contains(") Z "), "{state}");
    }

    /// The remote command, run by a local shell as sshd would.
    #[tokio::test]
    async fn remote_supervisor_stops_the_server_when_stdin_closes() {
        let argv = ["sh", "-c", "echo \"it's up: $0\"; exec sleep 60", "a b"].map(String::from);
        let remote = ssh_arguments("box", None, &argv).pop().unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", &remote]).stdin(Stdio::piped());
        let mut process = ServerProcess::spawn(command, true, "$ test".into()).unwrap();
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
        let remote = ssh_arguments("box", None, &argv).pop().unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", &remote]).stdin(Stdio::piped());
        let process = ServerProcess::spawn(command, true, "$ test".into()).unwrap();
        assert!(
            wait_until_exited(&process)
                .await
                .exit
                .unwrap()
                .contains('7')
        );
    }
}
