use super::*;
use std::{io::Write, process::Command};
use zip::{write::SimpleFileOptions, ZipWriter};
const REL: &str = r"natives\stm\product\model\esf\esf004\001\body.mesh.123";
// Only a synthetic directory created for the current test can be considered idle.
thread_local! {
    static FIXTURE_GAME:std::cell::RefCell<PathBuf> = std::cell::RefCell::new(PathBuf::new());
}
fn fixture_game(temp: &tempfile::TempDir) -> PathBuf {
    let game = temp.path().join("SF6");
    FIXTURE_GAME.with(|p| *p.borrow_mut() = game.clone());
    game
}
pub(crate) fn is_fixture(game: &Path) -> bool {
    FIXTURE_GAME.with(|p| p.borrow().as_path() == game)
}
fn pack(path: &Path, rel: &str) -> Result<()> {
    let mut z = ZipWriter::new(fs::File::create(path)?);
    for (p, data) in [
        (rel, "skin"),
        ("modinfo.ini", "name=春丽测试\nauthor=RingKit\nversion=1.2"),
    ] {
        z.start_file(p.replace('\\', "/"), SimpleFileOptions::default())?;
        z.write_all(data.as_bytes())?;
    }
    z.finish()?;
    Ok(())
}
#[test]
fn cycle() -> Result<()> {
    let d = tempfile::tempdir()?;
    let r = d.path().join("test");
    init(&r)?;
    let g = fixture_game(&d);
    fs::create_dir(&g)?;
    for f in ["StreetFighter6.exe", "re_chunk_000.pak"] {
        fs::write(g.join(f), "original")?
    }
    save(&r.join("game.json"), &g)?;
    save(&r.join("folder.json"), &d.path())?;
    let call = |op: &str, v: Value| request(&r, op, v, None);
    let cache = Path::new("../RingKit.data/loader/REFramework.zip");
    if cache.exists() {
        fs::copy(cache, r.join("loader/REFramework.zip"))?;
        call("loader", json!({"install":true}))?;
    } else {
        fs::write(g.join("dinput8.dll"), "external")?;
        fs::write(
            g.join("re2_fw_config.txt"),
            "LooseFileLoader_Enabled=false\nOther=true",
        )?;
        call("loader", json!({"install":true}))?;
    }
    assert!(online::ready(&g));
    let file = d.path().join("ChunLi-111-1-1111.zip");
    pack(&file, REL)?;
    let dl = call("watch", json!({"nexus":111,"since":0}))?;
    assert_eq!(dl["path"], json!(file));
    let saved = call("import", json!({"paths":[file],"nexus":111}))?;
    let id = &saved["ids"][0];
    let item = Mod::load(&r, id.as_str().context("missing id")?)?;
    assert_eq!(item.group, "春丽  /  服装 01");
    assert_eq!(item.name, "春丽测试");
    let toggle = |a: &Value, replace: bool| call("toggle", json!({"id":a,"replace":replace}));
    toggle(id, false)?;
    call("toggle", json!({"id":id,"enableOnly":true}))?;
    let p = g.join(REL);
    assert_eq!(fs::read_to_string(&p)?, "skin");
    assert_eq!(call("state", json!({}))?["mods"][0]["on"], true);
    let folder = d.path().join("服装");
    fs::create_dir_all(folder.join(REL).parent().unwrap())?;
    fs::write(folder.join(REL), "second")?;
    let second = call("import", json!({"paths":[folder]}))?;
    let other = &second["ids"][0];
    assert!(toggle(other, false)?["conflicts"].is_array());
    toggle(other, true)?;
    assert_eq!(fs::read_to_string(&p)?, "second");
    fs::write(&p, "changed")?;
    assert!(toggle(other, false).is_err());
    assert_eq!(fs::read_to_string(&p)?, "changed");
    fs::write(&p, "second")?;
    call("off", json!({}))?;
    assert!(!p.exists());
    fs::write(&p, "third-party")?;
    assert!(toggle(id, false).is_err());
    assert_eq!(fs::read_to_string(&p)?, "third-party");
    fs::remove_file(&p)?;
    for x in [id, other] {
        call("remove", json!({"id":x}))?;
    }
    assert!(Mod::list(&r)?.is_empty());
    for bad in [
        "../natives/stm/bad.tex.123",
        "natives/stm/bad.dll",
        "natives/stm/AUX.tex.12",
        "natives/stm/../../test.mesh.1",
    ] {
        pack(&file, bad)?;
        assert!(import(&r, &file, 0).is_err());
    }
    let seven = Path::new(r"C:\Program Files\7-Zip-Zstandard\7z.exe");
    if seven.exists() {
        let archive = d.path().join("服装.7z");
        assert!(Command::new(seven)
            .current_dir(folder)
            .arg("a")
            .arg(&archive)
            .arg("natives")
            .output()?
            .status
            .success());
        let items = import(&r, &archive, 0)?;
        toggle(&json!(items[0]), false)?;
        assert_eq!(fs::read_to_string(&p)?, "second");
        call("off", json!({}))?;
    }
    if cache.exists() {
        call("loader", json!({"install":false}))?;
        assert!(!g.join("dinput8.dll").exists());
    }
    assert_eq!(fs::read_to_string(g.join("re_chunk_000.pak"))?, "original");
    Ok(())
}
#[test]
#[ignore]
fn live() -> Result<()> {
    println!("Game: {}", detect().display());
    let versions = online::updates(vec![14, 616], &Default::default())?;
    assert!(
        versions
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["modId"] == 14 && m["version"].is_string()),
        "{versions}"
    );
    let mai = online::details(2417, &Default::default())?;
    let files = mai["files"].as_array().context("missing Mai variants")?;
    assert!(files
        .iter()
        .any(|f| f["fileId"] == 12938 && f["sqid"] == "MdICabzQG" && f["category"] == "MAIN"));
    let metadata = online::details(14, &Default::default())?;
    assert!(metadata["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["groupId"].is_number()));
    let body = online::description(14, &Default::default())?;
    assert!(body.as_str().is_some_and(|s| s.len() > 30));
    let translated=languages::translate(Path::new("."),"memory","春丽 Summer outfit C2\n嘉米 - Street wear\n蛛俐 alternate costume and color pack\nBattle music")?;
    println!("translations: {translated}");
    assert!(translated
        .as_str()
        .is_some_and(|s| s.contains("春丽") && s.contains("嘉米") && s.contains("蛛俐")));
    let test = online::search("Chun", true, 0, false)?;
    println!("{}", &test[0]["name"]);
    assert_eq!(test[0]["gameId"], 5329);
    let home = online::search("", false, 0, true)?;
    assert_eq!(home.as_array().unwrap().len(), 4);
    let value = online::protect(b"local-test", true)?;
    assert_eq!(&online::protect(&value, false)?, b"local-test");
    Ok(())
}

#[test]
fn download_into_selected_directory() -> Result<()> {
    use std::{cell::RefCell, io::Read, net::TcpListener};
    let temp = tempfile::tempdir()?;
    let r = temp.path().join("root");
    init(&r)?;
    let dir = temp.path().join("我的下载");
    fs::create_dir(&dir)?;
    save(&r.join("destination.json"), &dir)?;
    let src = temp.path().join("测试-456-1.zip");
    pack(&src, REL)?;
    let contents = fs::read(&src)?;
    let total = contents.len() as u64;
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/skin.zip", server.local_addr()?);
    let worker = std::thread::spawn(move || {
        let (mut sock, _) = server.accept().unwrap();
        let mut buf = [0u8; 4096];
        sock.read(&mut buf).unwrap();
        write!(
            sock,
            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        sock.write_all(&contents[..25]).unwrap();
        sock.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(180));
        sock.write_all(&contents[25..]).unwrap();
    });
    let events = RefCell::new(Vec::new());
    let report = |phase: &str, _: &str, n: u64, total: u64| {
        events.borrow_mut().push((phase.to_owned(), n, total))
    };
    let dest = transfer::available(&dir, "测试-456-1.zip")?;
    online::download(&url, &dest, transfer::MAX, &report, "下载中")?;
    worker.join().unwrap();
    assert!(
        events.borrow().iter().any(|(_, n, t)| *n > 0 && *n < *t),
        "{:?}",
        events.borrow()
    );
    assert!(same(&src, &dest)?);
    let ids = import_progress(&r, &dest, 456, "", &report)?;
    let game = fixture_game(&temp);
    fs::create_dir(&game)?;
    for f in ["StreetFighter6.exe", "re_chunk_000.pak"] {
        fs::write(game.join(f), "base")?
    }
    fs::write(game.join("dinput8.dll"), "loader")?;
    fs::write(
        game.join("re2_fw_config.txt"),
        "LooseFileLoader_Enabled=true",
    )?;
    let m = Mod::load(&r, &ids[0])?;
    deploy::apply(
        &r,
        &game,
        vec![deploy::Selection {
            pins: vec![],
            id: m.id.clone(),
            extra: false,
        }],
        &report,
    )?;
    assert_eq!(fs::read_to_string(game.join(REL))?, "skin");
    deploy::apply(&r, &game, vec![], &report)?;
    for phase in ["下载中", "解压中", "安装中"] {
        assert!(events
            .borrow()
            .iter()
            .any(|(s, n, t)| s == phase && n == t && *n > 0))
    }
    let dup = transfer::collect(&src, &dir, &report)?;
    assert_ne!(dup, dest);
    assert!(same(&dest, &dup)?);
    assert_eq!(transfer::collect(&dup, &dir, &report)?, dup);
    let invalid = dir.join("partial.zip");
    assert!(transfer::stream(&b"short"[..], &invalid, Some(900), 1000, &report, "下载中").is_err());
    assert!(!invalid.exists());
    transfer::stream(&b"unknown"[..], &invalid, None, 1000, &report, "下载中")?;
    assert!(events.borrow().contains(&("下载中".to_string(), 0, 0)));
    for bad in ["..\\a.zip", "a/b.zip", "bad.exe", "C:\\Downloads\\test.rar"] {
        assert!(transfer::available(&dir, bad).is_err())
    }
    assert!(!transfer::approved(&tauri::Url::parse(
        "https://nexusmods.com.example.org/skin.zip"
    )?));
    Ok(())
}

#[test]
fn priority_slots_repair_and_paks() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let r = temp.path().join("app");
    init(&r)?;
    let game = fixture_game(&temp);
    fs::create_dir_all(game.join("reframework/plugins"))?;
    for f in [
        "StreetFighter6.exe",
        "re_chunk_000.pak",
        "dinput8.dll",
        "amd_ags_x64.dll",
        "amd_ags_x64_real.dll",
        "reframework/plugins/SF6_CostumeSlotsNative.dll",
    ] {
        fs::write(game.join(f), "fixture")?
    }
    fs::write(
        game.join("re2_fw_config.txt"),
        "LooseFileLoader_Enabled=true",
    )?;
    save(&r.join("game.json"), &game)?;
    let call = |op: &str, v: Value| request(&r, op, v, None);
    let outfit = |name: &str| -> Result<String> {
        let dir = temp.path().join(name);
        fs::create_dir_all(dir.join(REL).parent().unwrap())?;
        fs::write(dir.join(REL), name)?;
        fs::write(dir.join(REL).with_file_name(format!("{name}.tex.1")), name)?;
        Ok(import(&r, &dir, 0)?.remove(0))
    };
    let a = outfit("alpha")?;
    let b = outfit("beta")?;
    call(
        "edit",
        json!({"id":a,"group":"春丽  /  服装 01","nexus":14,"version":"1.0"}),
    )?;
    assert_eq!(Mod::load(&r, &a)?.nexus, 14);
    call("toggle", json!({"id":a}))?;
    call("toggle", json!({"id":b,"overlay":true}))?;
    assert_eq!(fs::read_to_string(game.join(REL))?, "beta");
    assert!(game.join(REL).with_file_name("alpha.tex.1").exists());
    call("apply", json!({"plan":[{"id":a},{"id":b}]}))?;
    assert_eq!(fs::read_to_string(game.join(REL))?, "alpha");
    call("toggle", json!({"id":a,"extra":true}))?;
    assert_eq!(fs::read_to_string(game.join(REL))?, "beta");
    let extra = game
        .join(format!("reframework/costume_mods/Chun-Li/RingKit-{a}"))
        .join(REL);
    assert_eq!(fs::read_to_string(&extra)?, "alpha");
    call("toggle", json!({"id":a}))?;
    assert!(!extra.exists());
    let stage = temp.path().join("City");
    let stage_path = r"natives\stm\product\stage\city\wall.tex.1";
    fs::create_dir_all(stage.join(stage_path).parent().unwrap())?;
    fs::write(stage.join(stage_path), "city")?;
    let city = import(&r, &stage, 0)?.remove(0);
    assert!(Mod::load(&r, &city)?.stage);
    call("toggle", json!({"id":city,"extra":true}))?;
    let staged = game
        .join(format!("reframework/stage_mods/RingKit-{city}"))
        .join(stage_path);
    assert_eq!(fs::read_to_string(&staged)?, "city");
    call("toggle", json!({"id":city}))?;
    assert!(!staged.exists());
    fs::remove_file(game.join(REL))?;
    fs::write(game.join("StreetFighter6.exe"), "new build")?;
    assert_eq!(call("maintenance", json!({}))?, true);
    assert_eq!(fs::read_to_string(game.join(REL))?, "beta");
    assert_eq!(call("maintenance", json!({}))?, Value::Null);
    call("off", json!({}))?;
    assert!(!game.join(REL).exists());
    fs::write(game.join("re_chunk_000.pak.patch_001.pak"), "external")?;
    let pak = temp.path().join("outfit-345-1-10-1756446123.pak");
    fs::write(&pak, "bad")?;
    assert!(import(&r, &pak, 0).is_err());
    let mut body = vec![0u8; 128];
    body[..5].copy_from_slice(b"KPKA\x04");
    body[8] = 1;
    fs::write(&pak, &body)?;
    let p = import(&r, &pak, 0)?.remove(0);
    let source = Mod::load(&r, &p)?;
    assert_eq!((source.nexus, source.source_version), (345, "1.10".into()));
    body[127] = 7;
    fs::write(&pak, &body)?;
    let q = import(&r, &pak, 0)?.remove(0);
    call("apply", json!({"plan":[{"id":q},{"id":p}]}))?;
    let high = game.join("re_chunk_000.pak.patch_003.pak");
    assert_eq!(fs::read(&high)?, body);
    call("toggle", json!({"id":p}))?;
    assert!(!high.exists());
    assert_eq!(fs::read(game.join("re_chunk_000.pak.patch_002.pak"))?, body);
    call("toggle", json!({"id":a,"extra":true}))?;
    let restored = call("pure", json!({}))?;
    assert_eq!(restored["disabled"], 2);
    assert_eq!(restored["external"], json!(["dinput8.dll", "Slots Loader"]));
    assert!(!extra.exists());
    assert!(!game.join("re_chunk_000.pak.patch_002.pak").exists());
    assert_eq!(call("modded", json!({}))?, 2);
    assert_eq!(fs::read_to_string(&extra)?, "alpha");
    assert_eq!(fs::read(game.join("re_chunk_000.pak.patch_002.pak"))?, body);
    call("pure", json!({}))?;
    assert_eq!(
        fs::read_to_string(game.join("re_chunk_000.pak.patch_001.pak"))?,
        "external"
    );
    assert_eq!(
        fs::read_to_string(game.join("re_chunk_000.pak"))?,
        "fixture"
    );
    Ok(())
}
#[test]
fn pause_range_resume_and_changed_server() -> Result<()> {
    use std::{io::Read, net::TcpListener, time::Duration};
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let server = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/public", server.local_addr()?);
    // Start timing after the client opens the checkpoint. A slow disk must not
    // let both halves arrive before the first progress callback.
    let (advance, step) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        for attempt in 0..6 {
            let (mut conn, _) = server.accept().unwrap();
            let mut req = [0u8; 4096];
            let n = conn.read(&mut req).unwrap();
            let headers = String::from_utf8_lossy(&req[..n]).to_lowercase();
            if attempt % 2 == 0 {
                assert!(!headers.contains("range:"));
                write!(conn,"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n").unwrap();
                step.recv_timeout(Duration::from_secs(10)).unwrap();
                std::thread::sleep(Duration::from_millis(125));
                conn.write_all(b"abcd").unwrap();
                step.recv_timeout(Duration::from_secs(10)).unwrap();
                let _ = conn.write_all(b"efgh");
            } else {
                assert!(
                    headers.contains("range: bytes=4-") && headers.contains("if-range: \"v1\""),
                    "{headers}"
                );
                match attempt{
                    1=>write!(conn,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 4-7/8\r\nContent-Length: 4\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nefgh"),
                    3=>write!(conn,"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"v2\"\r\nConnection: close\r\n\r\nNEWBYTES"),
                    _=>write!(conn,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 2-7/8\r\nContent-Length: 6\r\nETag: \"v1\"\r\nConnection: close\r\n\r\ncdefgh"),
                }.unwrap();
            }
        }
    });
    for task in 1..=3 {
        let dest = root.join(format!("archive-{task}.zip"));
        let handle = resume::start(task, 0)?;
        let paused = resume::fetch(root, task, 14, 99, &url, &dest, &|_, _, n, _| {
            if n == 0 {
                advance.send(()).unwrap();
            }
            if n == 4 {
                handle.1.pause.store(true, Ordering::Release);
            }
        });
        advance.send(())?;
        handle.1.pause.store(false, Ordering::Release);
        assert!(paused.unwrap_err().to_string().contains("已暂停"));
        assert!(!dest.exists());
        let result = resume::fetch(root, task, 14, 99, &url, &dest, &|_, _, _, _| {});
        if task < 3 {
            result?;
            assert_eq!(
                fs::read_to_string(dest)?,
                if task == 1 { "abcdefgh" } else { "NEWBYTES" }
            );
        } else {
            assert!(result.is_err());
            assert!(!dest.exists());
            resume::discard(root, task, root)?;
        }
        assert!(!root.join(format!("resume-{task}.json")).exists());
    }
    worker.join().unwrap();
    Ok(())
}

#[test]
fn studio_options_per_file_and_snapshots() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("data");
    init(&root)?;
    let game = fixture_game(&temp);
    fs::create_dir(&game)?;
    for f in ["StreetFighter6.exe", "re_chunk_000.pak", "dinput8.dll"] {
        fs::write(game.join(f), "fixture")?
    }
    fs::write(
        game.join("re2_fw_config.txt"),
        "LooseFileLoader_Enabled=true",
    )?;
    save(&root.join("game.json"), &game)?;
    let call = |op: &str, v| request(&root, op, v, None);
    let pack = temp.path().join("Multi");
    let hair = Path::new(REL).with_file_name("hair.tex.123");
    for (name, info) in [
        ("base", ""),
        ("silver", "addonfor=base\nexclusivegroup=hair"),
        ("blue", "requires=base\nexclusivegroup=hair"),
    ] {
        let d = pack.join(name);
        fs::create_dir_all(d.join(REL).parent().unwrap())?;
        fs::write(d.join(REL), name)?;
        fs::write(d.join(&hair), name)?;
        fs::write(d.join("modinfo.ini"), format!("name={name}\n{info}"))?;
        for p in ["a.png", "b.png"] {
            fs::write(d.join(p), b"\x89PNG\r\n\x1a\ndata")?
        }
    }
    let ids = import(&root, &pack, 567)?;
    assert_eq!(ids.len(), 3);
    let mods = Mod::list(&root)?;
    let by_name = |name: &str| mods.iter().find(|m| m.name == name).unwrap().id.clone();
    let a = by_name("base");
    let b = by_name("silver");
    let c = by_name("blue");
    assert_eq!(mods[0].photos, 2);
    assert!(call("gallery", json!({"id":b,"index":1}))?
        .as_str()
        .unwrap()
        .starts_with("data:image/png"));
    assert!(call("toggle", json!({"id":b}))
        .unwrap_err()
        .to_string()
        .contains("base"));
    assert!(call("apply", json!({"plan":[{"id":a},{"id":b},{"id":c}]})).is_err());
    let plan = json!([{"id":a},{"id":b,"pins":[hair]}]);
    call("apply", json!({"plan":plan}))?;
    let active = deploy::current(&Mod::list(&root)?);
    call("pure", json!({}))?;
    call("modded", json!({}))?;
    assert_eq!(active, deploy::current(&Mod::list(&root)?));
    assert_eq!(fs::read_to_string(game.join(&hair))?, "silver");
    assert_eq!(fs::read_to_string(game.join(REL))?, "base");
    assert!(call("toggle", json!({"id":a})).is_err());
    assert!(call("removeMany", json!({"ids":[c,a]})).is_err());
    assert!(call("trash", json!({"id":a,"deactivate":true})).is_err());
    assert!(Mod::load(&root, &a)?.on);
    assert_eq!(fs::read_to_string(game.join(&hair))?, "silver");
    assert!(Mod::load(&root, &c).is_ok());
    let custom = call(
        "recipe",
        json!({"name":"custom","sources":{(a.clone()):[REL],(b.clone()):[hair]}}),
    )?;
    assert!(call("meshPreview", json!({"items":[[a,"..\\secret.mesh.1"]]})).is_err());
    assert!(call("meshPreview", json!({"items":[[a,REL]]})).is_err());
    let profile = handoff::pack(&root, &json!({"name":"test","plan":plan}))?;
    let preset = temp.path().join("test.json");
    save(&preset, &profile)?;
    let decoded = handoff::unpack(&root, &preset)?;
    assert_eq!(decoded["plan"][1]["pins"][0], json!(hair));
    assert_eq!(call("audit", json!({}))?["count"], 0);
    fs::write(game.join(REL), "external")?;
    assert_eq!(call("audit", json!({}))?["count"], 1);
    assert!(call("off", json!({})).is_err());
    assert_eq!(fs::read_to_string(game.join(REL))?, "external");
    fs::write(game.join(REL), "base")?;
    let outfit = Mod::load(&root, custom.as_str().unwrap())?;
    let zip = temp.path().join("export.zip");
    studio::export(&root, &outfit.id, &zip, &|_, _, _, _| {})?;
    assert!(studio::export(&root, &outfit.id, &zip, &|_, _, _, _| {}).is_err());
    let again = import(&root, &zip, 0)?;
    assert_eq!(again.len(), 1);
    let copy = Mod::load(&root, &again[0])?;
    assert_eq!(fs::read_to_string(copy.dir(&root).join(&hair))?, "silver");
    assert_eq!(
        call("storage", json!({}))?["duplicates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(outfit.recipe && outfit.requires.is_empty());
    assert_eq!(fs::read_to_string(outfit.dir(&root).join(&hair))?, "silver");
    assert!(call(
        "recipe",
        json!({"name":"bad","sources":{(a.clone()):["..\\evil"]}})
    )
    .is_err());
    call("off", json!({}))?;
    let last = call("snapshots", json!({}))?["history"][0]["plan"].clone();
    call("apply", json!({"plan":last}))?;
    assert_eq!(fs::read_to_string(game.join(&hair))?, "silver");
    let silver2 = temp.path().join("silverv2");
    fs::create_dir_all(silver2.join(REL).parent().unwrap())?;
    fs::write(silver2.join(&hair), "v2")?;
    fs::write(silver2.join(REL), "v2")?;
    let next = import(&root, &silver2, 567)?.remove(0);
    call("upgrade", json!({"old":b,"id":next}))?;
    assert!(!Mod::load(&root, &b)?.on);
    assert_eq!(fs::read_to_string(game.join(&hair))?, "v2");
    assert_eq!(fs::read_to_string(game.join(REL))?, "base");
    let rollback = call("snapshots", json!({}))?["history"][0]["plan"].clone();
    call("apply", json!({"plan":rollback}))?;
    assert_eq!(fs::read_to_string(game.join(&hair))?, "silver");
    call("removeMany", json!({"ids":[c,custom]}))?;
    assert_eq!(studio::removed(&root)?.len(), 2);
    call("restore", json!({"id":c}))?;
    assert!(Mod::load(&root, &c).is_ok());
    assert!(call("purge", json!({"ids":[custom,"../outside"]})).is_err());
    call("purge", json!({"ids":[custom]}))?;
    assert!(studio::removed(&root)?.is_empty());
    assert!(call("trash", json!({"id":b})).is_err());
    call("trash", json!({"id":b,"deactivate":true}))?;
    assert_eq!(fs::read_to_string(game.join(&hair))?, "base");
    call("restore", json!({"id":b}))?;
    assert!(!Mod::load(&root, &b)?.on);
    let report = call("pure", json!({}))?;
    assert_eq!(report["external"], json!(["dinput8.dll"]));
    assert!(!game.join(&hair).exists());
    assert!(game.join("dinput8.dll").exists());
    Ok(())
}

#[test]
fn request_isolation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    assert!(handoff::receive(root, &["nxm://other/mods/1/files/1".into()]).is_err());
    handoff::receive(
        root,
        &["nxm://streetfighter6/mods/14/files/123?key=mock%2Bencoded&expires=4000000000".into()],
    )?;
    let msg = handoff::inbox(root)?;
    assert_eq!(msg["file"], 123);
    assert!(!msg.to_string().contains("encoded"));
    let id = msg["ticket"].as_str().unwrap();
    assert!(handoff::credentials(root, id, 14, 456).is_err());
    assert_eq!(
        handoff::credentials(root, id, 14, 123)?.unwrap().0,
        "mock+encoded"
    );
    assert!(handoff::inbox(root)?.is_null());
    let first = resume::start(56788, 512)?;
    let second = resume::start(56789, 0)?;
    request(root, "pause", json!({"task":56788}), None)?;
    assert!(first.1.pause.load(Ordering::Acquire) && !second.1.pause.load(Ordering::Acquire));
    Ok(())
}

#[test]
fn mai_nexus_files() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("root");
    init(&root)?;
    let dest = root.join("downloads");
    let browser = temp.path().join("browser");
    fs::create_dir_all(&browser)?;
    save(&root.join("folder.json"), &browser)?;
    save(&root.join("destination.json"), &dest)?;
    let game = fixture_game(&temp);
    fs::create_dir_all(&game)?;
    for name in ["StreetFighter6.exe", "re_chunk_000.pak", "dinput8.dll"] {
        fs::write(game.join(name), "test")?;
    }
    fs::write(
        game.join("re2_fw_config.txt"),
        "LooseFileLoader_Enabled=true",
    )?;
    save(&root.join("game.json"), &game)?;
    let call = |op: &str, v| request(&root, op, v, None);
    let file = "Mai - Select Screen suit Over C1 2417 2 2026-08-04T13-46Z MdICabzQG.zip";
    let other = "Mai - Select Screen Outfit Over C2 2417 2 2026-08-04T13-46Z sb7TqQSwY.7z";
    let bare =
        "Mai - Select Screen Outfit Over C1 Barefoot 2417 2 2026-08-04T13-45Z mc9wEIA7Z (1).rar";
    assert!(!file.contains("-2417-"));
    for (name, slug) in [
        (file, "MdICabzQG"),
        (other, "sb7TqQSwY"),
        (bare, "mc9wEIA7Z"),
    ] {
        assert!(nexus_matches(name, 2417, slug, ""));
        assert!(nexus_matches(name, 2417, "", ""));
        assert!(!nexus_matches(name, 2418, slug, ""));
        assert!(!nexus_matches(name, 2417, "wrong", ""));
    }
    assert!(nexus_matches(
        "Mai-2417-1-1738738878 (2).zip",
        2417,
        "sb7TqQC1Q",
        "Mai-2417-1-1738738878.zip"
    ));
    assert!(!nexus_matches("bad-2417-2.exe", 2417, "", ""));
    assert!(transfer::files_url(2417, 12938).ends_with("?tab=files&file_id=12938"));
    let rel = r"natives\stm\product\model\esf\esf028\001\body.mesh.123";
    let cloth = r"natives\stm\product\model\esf\esf028\001\esf028_001_01.havokcloth.1.x64";
    for bad in [
        "esf028_001_01.x64",
        "test.havokcloth.dll.x64",
        "test.havokcloth.1.x64.exe",
    ] {
        assert!(target(&root, &format!(r"natives\stm\{bad}")).is_err());
    }
    assert!(target(&root, r"outside\test.havokcloth.1.x64").is_err());
    let watch = json!({"nexus":2417,"slug":"MdICabzQG","since":0,"task":117});
    fs::write(browser.join(other), "not selected")?;
    assert_eq!(call("watch", watch.clone())?, Value::Null);
    let mut zip = ZipWriter::new(fs::File::create(browser.join(file))?);
    zip.start_file(rel.replace('\\', "/"), SimpleFileOptions::default())?;
    zip.write_all(b"skin")?;
    zip.start_file(cloth.replace('\\', "/"), SimpleFileOptions::default())?;
    zip.write_all(b"cloth")?;
    zip.finish()?;
    let found = call("watch", watch)?;
    let batch = call(
        "import",
        json!({"task":117,"archive":true,"paths":[found["path"]],"nexus":2417}),
    )?;
    assert_eq!(batch["saved"], file);
    let id = &batch["ids"][0];
    let m = Mod::load(&root, id.as_str().unwrap())?;
    assert_eq!(m.source_version, "2");
    assert!(m.group.contains("不知火舞"));
    call("toggle", json!({"id":id}))?;
    assert_eq!(fs::read_to_string(game.join(rel))?, "skin");
    assert_eq!(fs::read_to_string(game.join(cloth))?, "cloth");
    call("off", json!({}))?;
    assert!(!game.join(cloth).exists());
    assert!(dest.join(file).exists());
    let len = dest.join(file).metadata()?.len();
    assert!(cached_archive(&dest, 2417, "wrong", file, len, 0).is_none());
    assert!(cached_archive(&dest, 2417, "MdICabzQG", file, len + 1, 0).is_none());
    assert!(cached_archive(&dest, 2417, "", "", len, 0).is_none());
    let cache = call(
        "portal",
        json!({"task":156,"nexus":2417,"file":12938,"slug":"MdICabzQG","reuse":true,"bytes":len}),
    )?;
    assert_eq!(cache["reused"], true);
    assert_eq!(cache["errors"], json!([]));
    let manual = import(&root, &dest.join(file), 0)?;
    assert_eq!(Mod::load(&root, &manual[0])?.nexus, 2417);
    let args = json!({"task":118,"nexus":2417,"slug":"MdICabzQG","saved":file});
    fs::write(dest.join(file), "invalid")?;
    let saved = call("installSaved", args.clone())?;
    assert_eq!(saved["saved"], file);
    assert!(!saved["errors"].as_array().unwrap().is_empty());
    pack(&dest.join(file), rel)?;
    assert_eq!(
        call("installSaved", args)?["ids"].as_array().unwrap().len(),
        1
    );
    assert!(call(
        "installSaved",
        json!({"task":119,"nexus":2417,"saved":format!("..\\{file}")})
    )
    .is_err());
    // Optional user-supplied fixture. Only the copy is passed to the installer.
    if let Some(original) = std::env::var_os("RINGKIT_MAI_C1_RAR") {
        let original = PathBuf::from(original);
        let name = original.file_name().unwrap().to_str().unwrap();
        let copy = dest.join(name);
        fs::copy(&original, &copy)?;
        assert_eq!(
            cached_archive(&dest, 2417, "MdICabzQG", "", 0, 9770),
            Some(copy.clone())
        );
        let result = call(
            "installSaved",
            json!({"task":120,"nexus":2417,"file":12938,
            "slug":"MdICabzQG","saved":name,"version":"2","destination":dest}),
        )?;
        assert_eq!(result["errors"], json!([]), "{result}");
        assert_eq!(result["ids"].as_array().unwrap().len(), 1);
        let id = result["ids"][0].as_str().unwrap();
        let outfit = Mod::load(&root, id)?;
        assert_eq!(outfit.group, "不知火舞  /  服装 01");
        assert_eq!(outfit.files.len(), 6);
        assert!(outfit.files.iter().any(|s| s == cloth));
        let mesh = outfit.files.iter().find(|s| preview::is_mesh(s)).unwrap();
        let view = |angle| call("meshPreview", json!({"items":[[id,mesh]],"angle":angle}));
        let scene = call("outfitScene", json!({"items":[[id,mesh]],"maps":[]}))?;
        assert_eq!(scene["parts"].as_array().unwrap().len(), 6);
        assert!(call(
            "outfitScene",
            json!({"items":[[id,mesh]],"maps":[[id,mesh]]})
        )
        .is_err());
        let front = view(0)?;
        assert!(front
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(front != view(2)?);
        let custom = call("recipe", json!({"name":"preview","sources":{(id):[mesh]}}))?;
        let saved = Mod::load(&root, custom.as_str().unwrap())?;
        assert!(saved.photos >= 1 && saved.cover == front.as_str().unwrap());
        if let Some(dir) = std::env::var_os("RINGKIT_TEST_IMAGES") {
            fs::copy(
                saved.dir(&root).join("cover"),
                PathBuf::from(dir).join("test-model.png"),
            )?;
        }
        call("toggle", json!({"id":id,"enableOnly":true}))?;
        for f in &outfit.files {
            assert!(same(&outfit.dir(&root).join(f), &game.join(f))?);
        }
        call("off", json!({}))?;
        assert!(outfit.files.iter().all(|f| !game.join(f).exists()));
        println!(
            "Mai C1 RAR retry: {} files / {} bytes deployed, verified and removed",
            outfit.files.len(),
            outfit.size
        );
    }
    Ok(())
}

#[test]
fn outfit_materials() -> Result<()> {
    let Some(original) = std::env::var_os("RINGKIT_TEXTURE_RAR") else {
        return Ok(());
    };
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    init(root)?;
    let id = &import(root, &PathBuf::from(original), 2443)?[0];
    let outfit = Mod::load(root, id)?;
    let collect = |f: fn(&str) -> bool| {
        outfit
            .files
            .iter()
            .filter(|s| f(s))
            .map(|s| (id.clone(), s.clone()))
            .collect()
    };
    let scene = preview::interactive(root, collect(preview::is_mesh), collect(material::albedo))?;
    assert_eq!(scene["maps"].as_array().unwrap().len(), 2);
    let recipe = studio::recipe(
        root,
        &json!({"name":"complete","sources":{(id):outfit.files}}),
        &|_, _, _, _| {},
    )?;
    let saved = Mod::load(root, &recipe)?;
    assert_eq!(saved.files.len(), outfit.files.len());
    assert!(saved.cover.starts_with("data:image/png;base64,"));
    if let Some(dir) = std::env::var_os("RINGKIT_TEST_IMAGES") {
        fs::write(
            PathBuf::from(&dir).join("test-scene.json"),
            serde_json::to_vec(&scene)?,
        )?;
        fs::copy(
            saved.dir(root).join("cover"),
            PathBuf::from(dir).join("test-outfit.png"),
        )?;
    }
    Ok(())
}

#[test]
fn sf6_resource_formats_and_cleanup() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("app");
    init(&root)?;
    let dir = root.join("downloads");
    let game = fixture_game(&temp);
    fs::create_dir_all(&game)?;
    for f in ["StreetFighter6.exe", "re_chunk_000.pak", "dinput8.dll"] {
        fs::write(game.join(f), "mock")?
    }
    fs::write(
        game.join("re2_fw_config.txt"),
        "LooseFileLoader_Enabled=true",
    )?;
    save(&root.join("game.json"), &game)?;
    let call = |op: &str, v| request(&root, op, v, None);
    for bad in [
        "x.dll.1",
        "x.exe.1.x64",
        "x.lua.20",
        "x.ps1.1",
        "x.havokcloth.dll.x64",
        "x.x64",
        "x.1",
        "x.unknown",
        "x.tex.1.exe",
        "x.zip",
        "x.sh.1.stm",
        "x.bat.23",
    ] {
        assert!(
            target(&root, &format!(r"natives\stm\{bad}")).is_err(),
            "{bad}"
        );
    }
    let zipname = "outfit-2417-2-1785852804.zip";
    let zip = dir.join(zipname);
    let cases = [
        "voice.sbnk.2.x64.en",
        "bgm.spck.1.x64.ja",
        "hub.tex.241101895.zhcn",
        "mesh.rmesh.1",
        "face.fextdata.4",
        "light.lmap.-330891258",
        "map.pfb.17.es419",
        "camera.mcamlist.10",
        "t.tml.20",
        "x.fchar.17",
        "fx.efx.1.ja",
        "q.somefuturetype.123.stm",
        "test.user.2.x64",
        "test.mesh.230110883",
        "hair.jcns.1",
        "file.tex",
        "body.havokcloth.1.x64",
    ];
    let mut z = ZipWriter::new(fs::File::create(&zip)?);
    for f in cases {
        z.start_file(
            format!("natives/stm/product/test/{f}"),
            SimpleFileOptions::default(),
        )?;
        z.write_all(f.as_bytes())?;
    }
    drop(z.finish()?);
    fs::write(dir.join("unrelated.zip"), "other")?;
    let imported = call("import", json!({"paths":[zip]}))?;
    let id = imported["ids"][0]
        .as_str()
        .with_context(|| imported.to_string())?;
    call("toggle", json!({"id":id}))?;
    for f in cases {
        assert_eq!(
            fs::read_to_string(game.join("natives/stm/product/test").join(f))?,
            f
        );
    }
    call("trash", json!({"id":id,"deactivate":true}))?;
    for f in cases {
        assert!(!game.join("natives/stm/product/test").join(f).exists());
    }
    let foreign = root.join("removed").join(id).join("personal.txt");
    fs::write(&foreign, "keep")?;
    assert!(call("purge", json!({"ids":[id]})).is_err());
    assert!(foreign.exists());
    fs::remove_file(foreign)?;
    call("purge", json!({"ids":[id]}))?;
    assert!(zip.exists());
    let items = call("archives", json!({}))?;
    assert_eq!(items.as_array().unwrap().len(), 1);
    let mut item = items[0].clone();
    item["size"] = json!(0);
    assert!(call("deleteArchive", json!({"directory":dir,"item":item})).is_err());
    item["name"] = json!(r"..\unrelated.zip");
    assert!(call("deleteArchive", json!({"directory":dir,"item":item})).is_err());
    call("deleteArchive", json!({"directory":dir,"item":items[0]}))?;
    assert!(!zip.exists() && dir.join("unrelated.zip").exists());
    Ok(())
}
#[test]
fn sf6_catalogue() -> Result<()> {
    if let Some(p) = std::env::var_os("RINGKIT_SF6_NAMES") {
        let list = fs::read_to_string(p)?;
        let mut count = 0;
        let mut types = std::collections::HashSet::new();
        for line in list.trim_start_matches('\u{feff}').lines() {
            let path = line.replace('/', "\\");
            safe(&path)?;
            ensure!(resource(&path), "not supported: {path}");
            types.insert(line.rsplit('/').next().unwrap().split('.').nth(1).unwrap());
            count += 1;
        }
        println!(
            "SF6 release list: {count} resource paths across {} types",
            types.len()
        );
        assert!(count > 200000);
    }
    Ok(())
}

#[test]
fn restore_managed_game() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path().join("app");
    init(&root)?;
    let game = fixture_game(&d);
    fs::create_dir(&game)?;
    for f in ["StreetFighter6.exe", "re_chunk_000.pak", "outside.txt"] {
        fs::write(game.join(f), "original")?;
    }
    save(&root.join("game.json"), &game)?;
    let call = |op: &str, v: Value| request(&root, op, v, None);
    let cache = Path::new("../RingKit.data/loader/REFramework.zip");
    let dll = game.join("dinput8.dll");
    let cfg = game.join("re2_fw_config.txt");
    if cache.is_file() {
        fs::copy(cache, root.join("loader/REFramework.zip"))?;
        call("loader", json!({"install":true}))?;
    } else {
        fs::write(&dll, "external")?;
        fs::write(&cfg, "LooseFileLoader_Enabled=true")?;
    }
    let zip = root.join("downloads/skin.zip");
    pack(&zip, REL)?;
    let id = import(&root, &zip, 0)?.remove(0);
    call("toggle", json!({"id":id}))?;
    let original = fs::read(&dll)?;
    let before = call("snapshots", json!({}))?;
    {
        let _download = resume::start(4443, 0)?;
        assert!(call("pure", json!({})).is_err());
    }
    fs::write(game.join(REL), "changed")?;
    assert!(call("pure", json!({})).is_err());
    assert_eq!(fs::read_to_string(game.join(REL))?, "changed");
    fs::write(game.join(REL), "skin")?;
    if cache.is_file() {
        fs::write(&dll, "not ours")?;
        assert!(call("pure", json!({})).is_err());
        assert_eq!(fs::read_to_string(&dll)?, "not ours");
        assert!(Mod::load(&root, &id)?.on);
        assert_eq!(fs::read_to_string(game.join(REL))?, "skin");
        assert_eq!(before, call("snapshots", json!({}))?);
        fs::write(&dll, &original)?;
    }
    let result = call("pure", json!({}))?;
    assert_eq!(result["disabled"], 1);
    assert_eq!(result["loader"], cache.is_file());
    assert_eq!(dll.exists(), !cache.is_file());
    assert_eq!(cfg.exists(), !cache.is_file());
    assert!(!online::owned(&root, &game));
    assert!(!game.join(REL).exists());
    assert!(!Mod::load(&root, &id)?.on);
    assert!(zip.is_file());
    for f in ["StreetFighter6.exe", "re_chunk_000.pak", "outside.txt"] {
        assert_eq!(fs::read_to_string(game.join(f))?, "original");
    }
    let snap = call("snapshots", json!({}))?;
    assert_eq!(snap["history"][0]["plan"][0]["id"], id);
    assert_eq!(call("pure", json!({}))?["disabled"], 0);
    assert_eq!(snap, call("snapshots", json!({}))?);
    assert_eq!(call("state", json!({}))?["lastMods"], 1);
    assert_eq!(deploy::last_count(&root, &d.path().join("other")), 0);
    {
        let _download = resume::start(4444, 0)?;
        assert!(call("modded", json!({})).is_err());
    }
    call("trash", json!({"id":id}))?;
    assert!(call("modded", json!({})).is_err());
    call("restore", json!({"id":id}))?;
    fs::write(game.join(REL), "external")?;
    assert!(call("modded", json!({})).is_err());
    assert_eq!(fs::read_to_string(game.join(REL))?, "external");
    assert_eq!(dll.exists(), !cache.is_file());
    fs::remove_file(game.join(REL))?;
    if cache.is_file() {
        fs::write(&dll, "third party")?;
        assert!(call("modded", json!({})).is_err());
        assert_eq!(fs::read_to_string(&dll)?, "third party");
        assert!(!game.join(REL).exists());
        assert!(!Mod::load(&root, &id)?.on);
        fs::remove_file(&dll)?;
    }
    save(&root.join("history.json"), &json!([]))?;
    assert_eq!(call("modded", json!({}))?, 1);
    assert_eq!(fs::read_to_string(game.join(REL))?, "skin");
    assert_eq!(fs::read(&dll)?, original);
    assert!(online::ready(&game));
    assert!(call("modded", json!({})).is_err());
    call("pure", json!({}))?;
    fs::remove_file(root.join("last-mod-setup.json"))?;
    assert_eq!(call("state", json!({}))?["lastMods"], 1);
    assert_eq!(call("modded", json!({}))?, 1);
    assert!(Mod::load(&root, &id)?.on);
    Ok(())
}

#[test]
fn public_build_ignores_legacy_key() -> Result<()> {
    let d = tempfile::tempdir()?;
    let root = d.path();
    init(root)?;
    fs::write(root.join("nexus.key"), "fixture")?;
    save(&root.join("game.json"), &root.join("not-a-game"))?;
    let info = request(root, "state", json!({}), None)?;
    assert_eq!(info["token"], cfg!(feature = "nexus-testing"));
    if !cfg!(feature = "nexus-testing") {
        assert!(request(root, "token", json!({"key":"fixture-value"}), None).is_err());
        assert!(request(root, "authorized", json!({"key":"fixture-value"}), None).is_err());
        assert_eq!(fs::read_to_string(root.join("nexus.key"))?, "fixture");
    }
    Ok(())
}
