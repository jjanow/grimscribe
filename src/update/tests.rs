use super::*;
use std::net::TcpListener;

#[test]
fn versions() {
    assert_eq!(parse_version("v0.3.0"), Some((0, 3, 0)));
    assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
    assert_eq!(parse_version("1.2.3-rc1"), Some((1, 2, 3)));
    assert_eq!(parse_version("nightly"), None);
    assert!(is_newer("v0.10.0", "0.9.9"));
    assert!(!is_newer("v0.2.0", "0.2.0"));
    assert!(!is_newer("v0.1.9", "0.2.0"));
    assert!(!is_newer("garbage", "0.2.0"));
}

/// The names in the release workflow and here have to stay the same, or old versions never find an update.
#[test]
fn the_release_workflow_uses_the_same_names() {
    let workflow = include_str!("../../.github/workflows/release.yml");
    for name in [
        "out/Grimscribe-windows-x64.exe",
        "out/grimscribe-linux-x64.tar.gz",
        "Grimscribe-macos-universal.zip out/",
    ] {
        assert!(workflow.contains(name), "{name}");
    }
    let known = [
        "Grimscribe-windows-x64.exe",
        "grimscribe-linux-x64.tar.gz",
        "Grimscribe-macos-universal.zip",
    ];
    assert!(asset_name().is_none_or(|name| known.contains(&name)));
}

fn release(tag: &str, url: &str, digest: Option<&str>) -> serde_json::Value {
    let mut asset = serde_json::json!({
        "name": asset_name().unwrap_or("none"),
        "browser_download_url": url,
    });
    if let Some(d) = digest {
        asset["digest"] = d.into();
    }
    serde_json::json!({
        "tag_name": tag,
        "html_url": "https://example.invalid/release",
        "assets": [{"name": "other.zip", "browser_download_url": "x", "digest": "sha256:00"}, asset],
    })
}

#[test]
fn release_parsing() {
    if asset_name().is_none() {
        return;
    }
    let good = format!("{DOWNLOADS}v9.0.0/file");
    let parse = |json| parse_release(&json, DOWNLOADS, "0.2.0");
    let found = parse(release("v9.0.0", &good, Some("SHA256:ABCD")))
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.version.as_str(), found.sha256.as_str()),
        ("9.0.0", "abcd")
    );
    assert!(
        parse(release("v0.2.0", &good, Some("sha256:ab")))
            .unwrap()
            .is_none()
    );
    assert!(parse(release("v9.0.0", &good, None)).is_err());
    let elsewhere = "https://github.com/someone/else/releases/download/file";
    assert!(parse(release("v9.0.0", elsewhere, Some("sha256:ab"))).is_err());
}

/// Answers each request with the next body, then stops.
fn serve(listener: TcpListener, bodies: Vec<Vec<u8>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for body in bodies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                request.push(byte[0]);
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        }
    })
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An old version sees a release on a stand-in for GitHub, downloads it, checks it and swaps itself for it; a
/// download that doesn't match its checksum changes nothing.
#[cfg(target_os = "linux")]
#[test]
fn an_old_version_updates_itself() {
    let id = std::process::id();
    let scratch = Scratch(std::env::temp_dir().join(format!("grimscribe-update-{id}")));
    let installed = scratch.0.join("installed");
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(scratch.0.join("grimscribe"), b"the new version").unwrap();
    let archive = scratch.0.join("release.tar.gz");
    let tar = std::process::Command::new("tar")
        .arg("-C")
        .arg(&scratch.0)
        .arg("-czf")
        .arg(&archive)
        .arg("grimscribe")
        .status()
        .unwrap();
    assert!(tar.success());
    let archive = std::fs::read(archive).unwrap();
    let digest: String = Sha256::digest(&archive)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let target = installed.join("grimscribe");
    std::fs::write(&target, b"the old version").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let answer = release(
        "v0.2.0",
        &format!("{base}file"),
        Some(&format!("sha256:{digest}")),
    );
    let answer = answer.to_string().into_bytes();
    let mut damaged = archive.clone();
    damaged[20] ^= 1;
    let server = serve(listener, vec![answer.clone(), answer, damaged, archive]);

    assert!(check_at(&base, &base, "0.2.0").unwrap().is_none());
    let found = check_at(&base, &base, "0.1.0").unwrap().unwrap();
    assert!(
        install(&found, &target)
            .unwrap_err()
            .contains("checksum mismatch")
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"the old version");
    assert_eq!(install(&found, &target).unwrap(), target);
    assert_eq!(std::fs::read(&target).unwrap(), b"the new version");
    // Nothing is left beside it.
    assert_eq!(std::fs::read_dir(&installed).unwrap().count(), 1);
    server.join().unwrap();
}
