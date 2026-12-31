use std::process::Command;

fn run(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_yoink"))
        .args(args)
        .output()
        .expect("failed to start yoink");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("expected UTF-8 output")
}

#[test]
fn no_arguments_shows_help() {
    let help = run(&["--help"]);
    assert!(help.contains("--version"));
    assert_eq!(run(&[]), help);
}

#[test]
fn version_matches_package() {
    assert_eq!(
        run(&["--version"]).trim(),
        concat!("yoink ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn batch_outputs_one_json_record_per_url() {
    use std::{
        fs,
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    fs::write(
        dir.path().join("urls.txt"),
        format!("# two items\n{url}\n\n{url}\n"),
    )
    .unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().unwrap();
            for line in BufReader::new(&socket).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Disposition: attachment; filename*=UTF-8''..%2Fcombo.txt\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc").unwrap();
        }
    });
    let output = Command::new(env!("CARGO_BIN_EXE_yoink"))
        .current_dir(dir.path())
        .env("YOINK_HOME", dir.path().join("home"))
        .args(["-i", "urls.txt", "-o", "out", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    server.join().unwrap();
    let records: Vec<serde_json::Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(records.len(), 2);
    for (record, name) in records.iter().zip(["combo.txt", "combo (1).txt"]) {
        assert_eq!(record["bytes"], 3);
        assert_eq!(fs::read(dir.path().join("out").join(name)).unwrap(), b"abc");
    }
}

#[test]
fn plugin_install_info_resolve_and_remove_lifecycle() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let plugin_dir = dir.path().join("my-plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    let marker = dir.path().join("should-not-run.txt");
    let exe = std::env::current_exe().unwrap();
    fs::write(
        plugin_dir.join("plugin.toml"),
        format!(
            "id = 'local-echo'\ncommand = '{}'\nargs = []\ndomains = ['local.example']\npriority = 7\n",
            exe.display()
        ),
    )
    .unwrap();

    let exec = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_yoink"))
            .env("YOINK_HOME", &home)
            .env_remove("YOINK_PLUGIN_DIR")
            .args(args)
            .output()
            .unwrap()
    };

    // Install by directory path
    let out = exec(&["plugin", "install", plugin_dir.to_str().unwrap(), "--json"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!marker.exists(), "install must never execute plugin binary");
    let installed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(installed["id"], "local-echo");
    assert_eq!(installed["source"], "registered");

    // Duplicate install is rejected
    assert!(
        !exec(&["plugin", "install", plugin_dir.to_str().unwrap()])
            .status
            .success()
    );

    // List and info reflect registered plugin
    let list_out = exec(&["plugin", "list", "--json"]);
    assert!(list_out.status.success(), "{list_out:?}");
    let listed: Vec<serde_json::Value> = serde_json::from_slice(&list_out.stdout).unwrap();
    assert!(
        listed
            .iter()
            .any(|p| p["id"] == "local-echo" && p["source"] == "registered")
    );

    let info_out = exec(&["plugin", "info", "local-echo", "--json"]);
    assert!(info_out.status.success(), "{info_out:?}");
    let info: serde_json::Value = serde_json::from_slice(&info_out.stdout).unwrap();
    assert_eq!(info["priority"], 7);

    // Resolve routes matching domain to the registered plugin
    let resolve_out = exec(&["plugin", "resolve", "https://sub.local.example/file"]);
    assert!(resolve_out.status.success(), "{resolve_out:?}");
    assert_eq!(
        String::from_utf8(resolve_out.stdout).unwrap().trim(),
        "local-echo"
    );

    // Cannot remove built-in plugin
    assert!(!exec(&["plugin", "remove", "http"]).status.success());

    // Remove succeeds without deleting user files
    let rm_out = exec(&["plugin", "remove", "local-echo"]);
    assert!(rm_out.status.success(), "{rm_out:?}");
    assert!(plugin_dir.join("plugin.toml").is_file());

    // Re-install via manifest path, delete directory on disk, verify remove STILL works
    assert!(
        exec(&[
            "plugin",
            "install",
            plugin_dir.join("plugin.toml").to_str().unwrap()
        ])
        .status
        .success()
    );
    fs::remove_dir_all(&plugin_dir).unwrap();
    assert!(!exec(&["plugin", "list"]).status.success());
    assert!(exec(&["plugin", "remove", "local-echo"]).status.success());
    assert!(exec(&["plugin", "list"]).status.success());
}
