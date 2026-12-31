use yoink_plugin::Registry;

#[test]
fn routes_only_matching_hosts() {
    let r = Registry::default();
    for (host, id) in [
        ("m.youtube.com", "yt-dlp"),
        ("youtu.be", "yt-dlp"),
        ("b23.tv", "yt-dlp"),
        ("www.reddit.com", "yt-dlp"),
        ("soundcloud.com", "yt-dlp"),
        ("artist.bandcamp.com", "yt-dlp"),
        ("clips.twitch.tv", "yt-dlp"),
        ("www.nicovideo.jp", "yt-dlp"),
        ("x.com", "gallery-dl"),
        ("www.pixiv.net", "gallery-dl"),
        ("bsky.app", "gallery-dl"),
        ("staff.tumblr.com", "gallery-dl"),
        ("www.artstation.com", "gallery-dl"),
        ("www.deviantart.com", "gallery-dl"),
        ("www.flickr.com", "gallery-dl"),
        ("danbooru.donmai.us", "gallery-dl"),
        ("yande.re", "gallery-dl"),
        ("gelbooru.com", "gallery-dl"),
        ("notyoutube.com", "http"),
        ("x.com.example.org", "http"),
    ] {
        assert_eq!(r.route(&format!("https://{host}/a"), None).unwrap(), id);
    }
    assert_eq!(r.route("https://x.com/a", Some("http")).unwrap(), "http");
    assert!(r.route("https://x.com", Some("invalid")).is_err());
    assert!(r.route("file:///etc/passwd", Some("yt-dlp")).is_err());
    assert!(r.route("https://me:pw@x.com", None).is_err());
}

#[test]
fn custom_priority_and_conflicts() {
    let root = tempfile::tempdir().unwrap();
    let add = |name: &str, id: &str, priority: i32| {
        let path = root.path().join(name);
        std::fs::create_dir(&path).unwrap();
        let exe = std::env::current_exe().unwrap();
        std::fs::write(
            path.join("plugin.toml"),
            format!(
                "id='{id}'\ncommand='{}'\ndomains=['example.com']\npriority={priority}",
                exe.display()
            ),
        )
        .unwrap();
    };
    add("a", "demo", 0);
    add("b", "preferred", 1);
    let r = Registry::from_dir(root.path()).unwrap();
    assert_eq!(
        r.route("https://sub.example.com", None).unwrap(),
        "preferred"
    );
    assert_eq!(
        r.route("https://sub.example.com", Some("demo")).unwrap(),
        "demo"
    );
    add("c", "demo", 3);
    assert!(Registry::from_dir(root.path()).is_err());
}

#[test]
fn rejects_invalid_ids_and_domains_and_exposes_details() {
    let root = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();

    for (folder, manifest) in [
        (
            "bad_id",
            format!(
                "id='bad id'\ncommand='{}'\ndomains=['example.com']",
                exe.display()
            ),
        ),
        (
            "builtin_id",
            format!(
                "id='http'\ncommand='{}'\ndomains=['example.com']",
                exe.display()
            ),
        ),
        (
            "upper_domain",
            format!(
                "id='upper'\ncommand='{}'\ndomains=['Example.com']",
                exe.display()
            ),
        ),
        (
            "empty_domains",
            format!("id='empty'\ncommand='{}'\ndomains=[]", exe.display()),
        ),
    ] {
        let dir = root.path().join(folder);
        std::fs::create_dir(&dir).unwrap();
        let plugin_dir = dir.join("p");
        std::fs::create_dir(&plugin_dir).unwrap();
        std::fs::write(plugin_dir.join("plugin.toml"), manifest).unwrap();
        assert!(Registry::from_dir(&dir).is_err(), "{folder} should fail");
    }

    let ok_root = root.path().join("valid");
    let ok_plugin = ok_root.join("sample");
    std::fs::create_dir_all(&ok_plugin).unwrap();
    std::fs::write(
        ok_plugin.join("plugin.toml"),
        format!(
            "id='sample_1'\ncommand='{}'\ndomains=['media.example.org']\npriority=5",
            exe.display()
        ),
    )
    .unwrap();
    let reg = Registry::from_dir(&ok_root).unwrap();
    let details = reg.details();
    assert_eq!(details.len(), 4);
    let sample = reg.detail("sample_1").unwrap();
    assert_eq!(sample.kind, "external");
    assert_eq!(sample.source, "env");
    assert_eq!(sample.domains, vec!["media.example.org"]);
    assert_eq!(sample.priority, 5);
}

#[test]
fn loads_extended_account_and_collection_manifest_fields() {
    let root = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let ok_dir = root.path().join("ok").join("ks");
    std::fs::create_dir_all(&ok_dir).unwrap();
    std::fs::write(
        ok_dir.join("plugin.toml"),
        format!(
            "id = 'ks_demo'\n\
             name = 'Demo Platform'\n\
             command = '{}'\n\
             domains = ['ks.example.org']\n\
             cookie_domains = ['.ks.example.org']\n\
             capabilities = ['inspect', 'download', 'account', 'collection']\n\
             priority = 12\n\
             [[presets]]\n\
             id = 'liked'\n\
             label = 'Liked Works'\n\
             url = 'https://ks.example.org/liked'\n",
            exe.display()
        ),
    )
    .unwrap();
    let reg = Registry::from_dir(&root.path().join("ok")).unwrap();
    assert!(reg.supports("ks_demo", "account"));
    assert!(reg.supports("ks_demo", "collection"));
    let info = reg.detail("ks_demo").unwrap();
    assert_eq!(info.name, "Demo Platform");
    assert_eq!(info.cookie_domains, vec![".ks.example.org"]);
    assert_eq!(info.presets.len(), 1);
    assert_eq!(info.presets[0].id, "liked");
    assert_eq!(reg.external_account_plugins().len(), 1);

    let bad_cap_dir = root.path().join("bad_cap").join("p");
    std::fs::create_dir_all(&bad_cap_dir).unwrap();
    std::fs::write(
        bad_cap_dir.join("plugin.toml"),
        format!(
            "id = 'badcap'\ncommand = '{}'\ndomains = ['a.example']\ncapabilities = ['teleport']\n",
            exe.display()
        ),
    )
    .unwrap();
    assert!(Registry::from_dir(&root.path().join("bad_cap")).is_err());

    let rel_cmd_dir = root.path().join("bad_rel").join("p");
    std::fs::create_dir_all(&rel_cmd_dir).unwrap();
    std::fs::write(
        rel_cmd_dir.join("plugin.toml"),
        "id = 'badrel'\ncommand = './evil.sh'\ndomains = ['a.example']\n",
    )
    .unwrap();
    assert!(Registry::from_dir(&root.path().join("bad_rel")).is_err());
}
