use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};
use yoink_core::DownloadRequest;
use yoink_download::Downloader;

const FULL: &str = "200 OK\r\nContent-Length: 6\r\n\r\nabcdef";
const CUT: &str = "200 OK\r\nContent-Length: 6\r\n\r\nabc";

#[tokio::test]
async fn http_errors_do_not_echo_signed_query_parameters() {
    let (_dir, mut req, _server) = fixture(vec!["404 Not Found\r\nContent-Length: 0\r\n\r\n"]);
    req.url.push_str("?token=private-value");
    let err = Downloader::new().unwrap().inspect(&req).await.unwrap_err();
    assert!(err.to_string().contains("404"));
    assert!(!format!("{err:#}").contains("private-value"));
}
const REST: &str =
    "206 Partial Content\r\nContent-Range: bytes 3-5/6\r\nContent-Length: 3\r\n\r\ndef";

fn fixture(
    responses: Vec<&'static str>,
) -> (
    tempfile::TempDir,
    DownloadRequest,
    thread::JoinHandle<Vec<String>>,
) {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let req = DownloadRequest {
        url: format!("http://{}/file.txt", listener.local_addr().unwrap()),
        directory: dir.path().to_owned(),
        sha256: None,
        retries: 1,
        proxy: None,
        video_cookies: None,
        gallery_config: None,
        platform_auth: None,
        rate_limit: None,
        output_template: None,
        audio_only: false,
        subtitles: false,
        thumbnail: false,
    };
    let server = thread::spawn(move || {
        responses
            .into_iter()
            .map(|response| {
                let (mut socket, _) = listener.accept().unwrap();
                let headers = BufReader::new(&socket)
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                write!(
                    socket,
                    "HTTP/1.1 {response}",
                    response =
                        response.replacen("\r\n", "\r\nConnection: close\r\nETag: \"v1\"\r\n", 1)
                )
                .unwrap();
                headers
            })
            .collect()
    });
    (dir, req, server)
}

#[tokio::test]
async fn resume_or_restart_without_duplicate_bytes() {
    for response in [
        REST,
        FULL,
        "416 Range Not Satisfiable\r\nContent-Length: 0\r\n\r\n",
    ] {
        let (_dir, req, server) = fixture(vec![CUT, FULL, response]);
        let file = Downloader::new()
            .unwrap()
            .download(&req, |_| {})
            .await
            .unwrap();
        assert_eq!(fs::read(file.path).unwrap(), b"abcdef");
        let requests = server.join().unwrap();
        assert!(requests[2].contains("range: bytes=3-"));
        assert!(requests[2].contains("if-range: \"v1\""));
    }
}

#[tokio::test]
async fn rejects_wrong_resume_offset() {
    let wrong = "206 Partial Content\r\nContent-Range: bytes 2-4/6\r\nContent-Length: 3\r\n\r\ncde";
    let (dir, req, _server) = fixture(vec![CUT, FULL, wrong]);
    let err = Downloader::new()
        .unwrap()
        .download(&req, |_| {})
        .await
        .unwrap_err();
    assert!(err.to_string().contains("Content-Range"));
    assert!(!dir.path().join("file.txt").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn dangling_link_is_an_occupied_name() {
    let (dir, req, _server) = fixture(vec![FULL]);
    let link = dir.path().join("file.txt");
    std::os::unix::fs::symlink("missing", &link).unwrap();
    let file = Downloader::new()
        .unwrap()
        .download(&req, |_| {})
        .await
        .unwrap();
    assert_eq!(file.path, dir.path().join("file (1).txt"));
    assert!(link.is_symlink());
}

#[tokio::test]
async fn bad_hash_never_publishes() {
    let (dir, mut req, _server) = fixture(vec![FULL]);
    req.sha256 = Some("0".repeat(64));
    let err = Downloader::new()
        .unwrap()
        .download(&req, |_| {})
        .await
        .unwrap_err();
    assert!(err.to_string().contains("mismatch"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn inspect_and_download_preserve_existing_file() {
    let (dir, req, _server) = fixture(vec![FULL, FULL]);
    let client = Downloader::new().unwrap();
    let original = dir.path().join("file.txt");
    fs::write(&original, "old").unwrap();
    let plan = client.inspect(&req).await.unwrap();
    assert!(!plan.destination.exists());
    let file = client.download(&req, |_| {}).await.unwrap();
    assert_eq!(file.path, dir.path().join("file (1).txt"));
    assert_eq!(fs::read(original).unwrap(), b"old");
    assert_eq!(
        file.sha256,
        "bef57ec7f53a6d40beb640a780a639c83bc29ac8a9816f1fc6c5c6dcd93c4721"
    );
}

#[test]
fn proxy_validation_accepts_http_and_socks5_and_rejects_bad_schemes() {
    assert!(Downloader::with_proxy(Some("http://127.0.0.1:7890")).is_ok());
    assert!(Downloader::with_proxy(Some("socks5://127.0.0.1:1080")).is_ok());
    assert!(Downloader::with_proxy(Some("socks5h://127.0.0.1:1080")).is_ok());
    assert!(Downloader::with_proxy(Some("file:///etc/passwd")).is_err());
    assert!(Downloader::with_proxy(Some("ftp://127.0.0.1:21")).is_err());
}
