use super::*;

fn host() -> Host {
    Host {
        home: "/home/ana".into(),
        uid: 1001,
        gid: 1002,
        rootless: false,
        devices: vec!["/dev/kfd".into(), "/dev/dri".into()],
        groups: vec![44, 109],
    }
}

fn container(runtime: Runtime) -> Container<'static> {
    Container {
        runtime,
        image: " ",
        models_dir: "",
        extensions_dir: "~/ext",
    }
}

fn line(runtime: Runtime, host: &Host, name: Option<&str>, port: Option<u16>) -> String {
    let arguments = ["serve".to_string()];
    let run = container(runtime).run(host, name, port, &arguments);
    run.unwrap().argv.join(" ")
}

#[test]
fn podman_keeps_the_user_and_its_groups() {
    let line = line(Runtime::Podman, &host(), Some("n"), Some(8090));
    assert_eq!(
        line,
        "podman run --rm --name n -p 127.0.0.1:8090:8080 --device /dev/kfd \
         --device /dev/dri --ulimit memlock=-1:-1 \
         --userns=keep-id:uid=1000,gid=1000 --group-add keep-groups \
         -e GUFO_MODELS_DIR=/models -e GUFO_EXTENSIONS_DIR=/extensions \
         -v /home/ana/.local/share/gufo/models:/models:z \
         -v /home/ana/ext:/extensions:z \
         ghcr.io/gufo-org/toolboxes/gufo-runtime:latest gufo serve"
    );
}

#[test]
fn docker_runs_as_the_user_with_numbered_groups() {
    let line_ = line(Runtime::Docker, &host(), None, None);
    assert!(
        line_.starts_with("docker run --rm --pull=never --device"),
        "{line_}"
    );
    assert!(line_.contains("--user 1001:1002 -e HOME=/tmp --group-add 44 --group-add 109"));
    assert!(!line_.contains("keep-"));

    let rootless = Host {
        rootless: true,
        ..host()
    };
    assert!(line(Runtime::Docker, &rootless, None, None).contains("--user 0:0"));
}

#[test]
fn files_named_by_path_are_mounted() {
    let file = std::env::current_exe().unwrap().display().to_string();
    let arguments = [file.clone(), "/".into(), "/no/such".into(), "qwen".into()];
    let run = container(Runtime::Docker)
        .run(&host(), None, None, &arguments)
        .unwrap();
    let mounts: Vec<&String> = run.argv.iter().filter(|a| a.ends_with(":ro,z")).collect();
    // A Windows path has a drive colon, which `-v` would read as a separator.
    // Containers only run on Linux, so there it is simply never mounted.
    let mounted = format!("{file}:{file}:ro,z");
    let expected: &[&String] = if cfg!(windows) { &[] } else { &[&mounted] };
    assert_eq!(mounts, expected);
}

#[test]
fn an_image_cannot_pass_as_an_option() {
    for image in ["--privileged", "a b"] {
        let container = Container {
            image,
            ..container(Runtime::Podman)
        };
        assert!(container.pull().is_err(), "{image}");
    }
}
