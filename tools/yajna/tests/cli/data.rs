use std::fs;
use std::path::Path;

use crate::common::*;

#[test]
fn data_add_and_get_draw_a_progress_bar_on_a_terminal_and_none_in_a_pipe() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let outside = tempfile::tempdir().unwrap();
    let mut x = 11u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let a_path = outside.path().join("a.bin");
    fs::write(&a_path, &a).unwrap();
    let bar = [("YAJNA_PROGRESS", "1")];

    // in a pipe, as here, no bar: the lines saying what was done are all there is
    let out = lab.run(&[
        "data",
        "add",
        a_path.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains('\r'), "{:?}", out.stderr);
    let id = &lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();

    // drawn (YAJNA_PROGRESS=1 stands in for a terminal), ending full, then cleared
    let out = lab.run_with(
        &[
            "data",
            "add",
            a_path.to_str().unwrap(),
            "--project",
            "PRJ-0001",
            "--title",
            "Again",
        ],
        None,
        &bar,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("\rstoring ["), "{:?}", out.stderr);
    assert!(
        out.stderr.contains("100% 3.0 MB of 3.0 MB"),
        "{:?}",
        out.stderr
    );
    assert!(out.stderr.contains("\r\x1b[K"), "{:?}", out.stderr);

    // another machine pulls from the lab store, then writes the file out
    let store = lab.root.join(".cache/data/yajna/store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", store.to_str().unwrap()),
    )
    .unwrap();
    let other = lab.root.join(".cache/other").to_str().unwrap().to_string();
    let out = lab.run_with(
        &["data", "get", id],
        None,
        &[("XDG_DATA_HOME", other.as_str()), bar[0]],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(out.stderr.contains("\rlab → local ["), "{:?}", out.stderr);
    assert!(
        out.stderr.contains("\rwriting [") && out.stderr.contains(" of 3.0 MB"),
        "{:?}",
        out.stderr
    );
    // the bar is off the line before the line saying what was written
    assert!(
        out.stderr
            .contains(&format!("\r\x1b[K{id}: data/{id}/a.bin from local")),
        "{:?}",
        out.stderr
    );

    // YAJNA_PROGRESS=0 turns it off
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    let out = lab.run_with(&["data", "get", id], None, &[("YAJNA_PROGRESS", "0")]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains('\r'), "{:?}", out.stderr);
}

#[test]
fn data_add_stores_deduplicated_get_rebuilds_and_status_reports_where() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let outside = tempfile::tempdir().unwrap();
    let mut x = 7u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let mut b = a.clone();
    b.splice(1_000_000..1_000_000, *b"a small edit");
    fs::write(outside.path().join("a.bin"), &a).unwrap();
    fs::write(outside.path().join("b.bin"), &b).unwrap();
    let a_path = outside.path().join("a.bin");
    let out = lab.run(&[
        "data",
        "add",
        a_path.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&lab.path(&out));
    assert!(page.contains("store: xet"), "{page}");
    assert!(page.contains("size: 3000000\n"), "{page}");
    let id = &lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(page.contains(&format!("path: data/{id}/a.bin")), "{page}");
    assert!(lab.read(&lab.root.join(".gitignore")).contains("/data/\n"));
    let store = lab.root.join(".cache/data/yajna/store");
    assert!(store.join("store.toml").is_file());

    // the second version finds the first's chunks and stores little
    let b_path = outside.path().join("b.bin");
    let out = lab.run(&["data", "add", b_path.to_str().unwrap(), "--title", "Edited"]);
    assert!(
        out.code != 0 && out.stderr.contains("--project"),
        "{}",
        out.stderr
    );
    assert_eq!(
        walk(&store.join("shards")).len(),
        1,
        "nothing stored for a refused add"
    );
    let out = lab.run(&[
        "data",
        "add",
        b_path.to_str().unwrap(),
        "--title",
        "Edited",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("of it already there"), "{}", out.stderr);
    let xorb_bytes: u64 = walk(&store.join("xorbs"))
        .iter()
        .map(|p| fs::metadata(p).unwrap().len())
        .sum();
    assert!(
        xorb_bytes < 3_000_000 + 500_000,
        "{xorb_bytes} bytes of xorbs for two versions"
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // get writes it where the page says, status says so
    let out = lab.run(&["data", "status", id]);
    assert!(
        out.stdout.contains("missing") && out.stdout.contains("local: whole"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(lab
        .run(&["data", "status"])
        .stdout
        .contains(&format!("data/{id}/a.bin  3.0 MB  here")));
    assert!(lab
        .run(&["data", "get", &format!("data/{id}/a.bin")])
        .stderr
        .contains("here already"));

    // another machine: empty `local`, the first one's store configured as `lab`
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", store.to_str().unwrap()),
    )
    .unwrap();
    let other = [(
        "XDG_DATA_HOME",
        lab.root.join(".cache/other").to_str().unwrap().to_string(),
    )];
    let other: Vec<(&str, &str)> = other.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let out = lab.run_with(&["data", "status", id], None, &other);
    assert!(
        out.stdout.contains("local: -, lab: whole"),
        "{}",
        out.stdout
    );
    let out = lab.run_with(&["data", "get", id, "--from", "lab"], None, &other);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );

    // a damaged xorb is caught, not written out
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    for p in walk(&store.join("xorbs")) {
        let mut bytes = fs::read(&p).unwrap();
        bytes[100] ^= 0xff;
        fs::write(&p, bytes).unwrap();
    }
    let out = lab.run(&["data", "get", id]);
    assert_ne!(out.code, 0);
    assert!(!lab.root.join(format!("data/{id}/a.bin")).exists());

    // a file inside the repo keeps its path; a folder waits for bundles
    fs::create_dir_all(lab.root.join("raw")).unwrap();
    fs::write(lab.root.join("raw/c.bin"), b"inside the repo").unwrap();
    let out = lab.run(&[
        "data",
        "add",
        lab.root.join("raw/c.bin").to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab.read(&lab.path(&out)).contains("path: raw/c.bin"));
    assert!(lab
        .read(&lab.root.join(".gitignore"))
        .contains("/raw/c.bin\n"));
}

#[cfg(unix)]
#[test]
fn data_push_and_pull_reach_a_store_over_ssh_and_zstd_is_an_option() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    // "oppy": a store reached through an ssh that runs the command here; nothing but sh and
    // tar on its side, and a space in its path
    let far = empty();
    let calls = far.root.join("ssh.log");
    let (_bin, path) = fake_bin(&[(
        "ssh",
        &format!(
            "echo \"$*\" >> '{}'\n\
             while [ $# -gt 0 ]; do case \"$1\" in -t|-T) shift;; -o) shift 2;; *) break;; esac; done\n\
             shift\nexec sh -c \"$*\"",
            calls.display()
        ),
    )]);
    let store = far.root.join("yajna store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!(
            "[stores]\noppy = {{ ssh = \"oppy\", path = {:?} }}\n",
            store.to_str().unwrap()
        ),
    )
    .unwrap();
    let here = |data: &str| -> Vec<(&'static str, String)> {
        vec![
            ("PATH", path.clone()),
            (
                "XDG_DATA_HOME",
                lab.root
                    .join(".cache")
                    .join(data)
                    .to_str()
                    .unwrap()
                    .to_string(),
            ),
        ]
    };
    let run = |args: &[&str], data: &str| {
        let env = here(data);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        lab.run_with(args, None, &env)
    };
    let outside = tempfile::tempdir().unwrap();
    let a: Vec<u8> = (0..2_000_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect();
    fs::write(outside.path().join("a.bin"), &a).unwrap();

    // add --to pushes at once
    let out = run(
        &[
            "data",
            "add",
            outside.path().join("a.bin").to_str().unwrap(),
            "--project",
            "PRJ-0001",
            "--to",
            "oppy",
        ],
        "laptop",
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pushed 1 file(s) to oppy"),
        "{}",
        out.stderr
    );
    let id = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(store.join("store.toml").is_file());
    assert!(!walk(&store.join("xorbs")).is_empty());
    assert!(!store.join(".incoming").exists() || walk(&store.join(".incoming")).is_empty());
    let out = run(&["data", "status", &id], "laptop");
    assert!(
        out.stdout.contains("local: whole, oppy: whole"),
        "{}",
        out.stdout
    );

    // another machine with an empty local store: get pulls from oppy, then writes the file
    let out = run(&["data", "get", &id], "other");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pulled 1 file(s) from oppy"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(run(&["data", "status", &id], "other")
        .stdout
        .contains("local: whole"));

    // push with [data] push, and a second push sends nothing
    let mut cfg = lab.read(&lab.root.join("yajna.toml"));
    cfg.push_str("\n[data]\npush = [\"oppy\"]\ncompression = \"zstd\"\n");
    fs::write(lab.root.join("yajna.toml"), cfg).unwrap();
    let text = "a line of a table, again and again\n".repeat(60_000);
    fs::write(outside.path().join("t.csv"), &text).unwrap();
    let out = run(
        &[
            "data",
            "add",
            outside.path().join("t.csv").to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ],
        "laptop",
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let t_id = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    // zstd, the scheme outside the Xet spec, in the new xorb
    let zstd_xorbs = walk(&lab.root.join(".cache/laptop/yajna/store/xorbs"))
        .into_iter()
        .filter(|p| fs::read(p).unwrap()[4] == 0x80)
        .count();
    assert_eq!(zstd_xorbs, 1);
    let out = run(&["data", "push"], "laptop");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pushed 1 file(s) to oppy"),
        "{}",
        out.stderr
    );
    assert!(run(&["data", "push"], "laptop")
        .stderr
        .contains("holds them all already"));

    // pull into a third machine without writing anything out, then get from local alone
    let out = run(&["data", "pull", &t_id, "--from", "oppy"], "third");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!lab.root.join(format!("data/{t_id}/t.csv")).exists());
    fs::write(lab.root.join(".cache/config/yajna/config.toml"), "").unwrap();
    let out = run(&["data", "get", &t_id], "third");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read_to_string(lab.root.join(format!("data/{t_id}/t.csv"))).unwrap(),
        text
    );
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!(
            "[stores]\noppy = {{ ssh = \"oppy\", path = {:?} }}\n",
            store.to_str().unwrap()
        ),
    )
    .unwrap();
    // the laptop holds t whole, so oppy may let it go; its xorbs go, a's stay
    let out = run(&["data", "drop", &t_id, "--from", "oppy"], "laptop");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains("dropped 1 page(s) from oppy: 1 file(s), 1 xorb(s)"),
        "{}",
        out.stderr
    );
    assert!(!store.join("locks/drop").exists());
    let out = run(&["data", "status"], "laptop");
    let line = |id: &str| {
        out.stdout
            .lines()
            .find(|l| l.starts_with(id))
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        line(&t_id).contains("local: whole, oppy: -  (1 copy)"),
        "{}",
        out.stdout
    );
    assert!(
        line(&id).contains("local: whole, oppy: whole  (2 copies)"),
        "{}",
        out.stdout
    );
    // a store that is not configured is named in the error
    let out = run(&["data", "push", "--to", "nowhere"], "laptop");
    assert!(
        out.code != 0 && out.stderr.contains("no store nowhere"),
        "{}",
        out.stderr
    );
    // the far side saw only sh commands, no yajna
    let log = fs::read_to_string(&calls).unwrap();
    assert!(log.contains("tar -cf - -T -"), "{log}");
    assert!(
        log.lines()
            .filter(|l| l.starts_with("-T oppy "))
            .all(|l| l.starts_with("-T oppy cd ") || l.starts_with("-T oppy mkdir -p ")),
        "{log}"
    );
}

#[test]
fn data_drop_keeps_copies_and_shared_xorbs_and_free_keeps_what_no_store_holds() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let lab_store = lab.root.join(".cache/lab-store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let local = lab.root.join(".cache/data/yajna/store");
    let outside = tempfile::tempdir().unwrap();
    let mut x = 11u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let mut b = a.clone();
    b.splice(2_000_000..2_000_000, *b"b differs here");
    fs::write(outside.path().join("a.bin"), &a).unwrap();
    fs::write(outside.path().join("b.bin"), &b).unwrap();
    let add = |name: &str| {
        let out = lab.run(&[
            "data",
            "add",
            outside.path().join(name).to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string()
    };
    let a_id = add("a.bin");
    let b_id = add("b.bin");

    // only local holds a: refused, nothing removed
    let xorbs = |s: &Path| walk(&s.join("xorbs")).len();
    let before = xorbs(&local);
    let out = lab.run(&["data", "drop", &a_id, "--from", "local"]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("0 other store(s) hold it whole, 1 needed"),
        "{}",
        out.stderr
    );
    assert_eq!(xorbs(&local), before);

    // once lab holds a, local may let it go; b, which shares most of a's chunks, stays whole
    assert_eq!(lab.run(&["data", "push", &a_id, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "drop", &a_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["data", "status"]);
    assert!(
        out.stdout.contains(&format!(
            "{a_id}  data/{a_id}/a.bin  3.0 MB  missing  local: -, lab: whole  (1 copy)"
        )),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains(&format!(
            "{b_id}  data/{b_id}/b.bin  3.0 MB  missing  local: whole, lab: -  (1 copy)"
        )),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", &b_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{b_id}/b.bin"))).unwrap(),
        b
    );
    // and a comes back from lab
    let out = lab.run(&["data", "get", &a_id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{a_id}/a.bin"))).unwrap(),
        a
    );

    // with copies = 2, one other store is not enough
    let mut cfg = lab.read(&lab.root.join("yajna.toml"));
    cfg.push_str("\n[data]\ncopies = 2\n");
    fs::write(lab.root.join("yajna.toml"), &cfg).unwrap();
    assert_eq!(lab.run(&["data", "push", &b_id, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "drop", &b_id, "--from", "local"]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("1 other store(s) hold it whole (lab), 2 needed"),
        "{}",
        out.stderr
    );
    fs::write(
        lab.root.join("yajna.toml"),
        cfg.replace("copies = 2", "copies = 1"),
    )
    .unwrap();

    // a drop in progress holds off writers, and a writer holds off a drop
    let wait = [("YAJNA_LOCK_WAIT", "0")];
    fs::create_dir_all(local.join("locks/drop")).unwrap();
    let out = lab.run_with(
        &[
            "data",
            "add",
            outside.path().join("a.bin").to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ],
        None,
        &wait,
    );
    assert!(
        out.code != 0 && out.stderr.contains("being dropped from"),
        "{}",
        out.stderr
    );
    fs::remove_dir(local.join("locks/drop")).unwrap();
    fs::create_dir_all(local.join("locks/write-123-abc")).unwrap();
    let out = lab.run_with(&["data", "drop", &b_id, "--from", "local"], None, &wait);
    assert!(
        out.code != 0 && out.stderr.contains("in use by another yajna"),
        "{}",
        out.stderr
    );
    assert!(
        !local.join("locks/drop").exists(),
        "the drop lock is released on giving up"
    );
    fs::remove_dir(local.join("locks/write-123-abc")).unwrap();

    // `get` pulled a back into local; both dropped from it, local holds no xorb any more
    let out = lab.run(&["data", "drop", &a_id, &b_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(xorbs(&local), 0);
    assert!(walk(&local.join("files")).is_empty() && walk(&local.join("shards")).is_empty());

    // free: the copy goes when unchanged and held, stays when changed
    let out = lab.run(&["data", "free", &a_id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!lab.root.join(format!("data/{a_id}")).exists());
    fs::write(
        lab.root.join(format!("data/{b_id}/b.bin")),
        b"edited by hand",
    )
    .unwrap();
    let out = lab.run(&["data", "free", &b_id]);
    assert!(
        out.code != 0 && out.stderr.contains("differs from what the page names"),
        "{}",
        out.stderr
    );
    assert!(lab.root.join(format!("data/{b_id}/b.bin")).exists());
}

#[test]
fn data_add_stores_a_folder_as_one_bundle_get_only_writes_part_and_drop_keeps_files_another_bundle_names(
) {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let lab_store = lab.root.join(".cache/lab-store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let outside = tempfile::tempdir().unwrap();
    let mut x = 7u64;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    };
    // two imaging sessions sharing a calibration frame
    let dark = noise(400_000);
    let files: Vec<(&str, &str, Vec<u8>)> = vec![
        ("s1", "frames/t0001.tif", noise(300_000)),
        ("s1", "frames/t0002.tif", noise(300_000)),
        ("s1", "calib/dark.tif", dark.clone()),
        ("s1", "acquisition notes.txt", b"objective 63x\n".to_vec()),
        ("s1", "empty.log", Vec::new()),
        ("s2", "frames/t0001.tif", noise(300_000)),
        ("s2", "calib/dark.tif", dark.clone()),
    ];
    for (s, rel, bytes) in &files {
        let p = outside.path().join(s).join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }
    let add = |s: &str| {
        let out = lab.run(&[
            "data",
            "add",
            outside.path().join(s).to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let page = lab.path(&out);
        (
            page.file_name().unwrap().to_string_lossy()[..19].to_string(),
            out.stderr,
            lab.read(&page),
        )
    };
    let (s1, err, page) = add("s1");
    assert!(
        err.contains(&format!(
            "{s1}: s1/ stored in local as a bundle of 5 file(s)"
        )),
        "{err}"
    );
    assert!(
        page.contains("kind: bundle\nfiles: 5\n") && page.contains("size: 1000014\n"),
        "{page}"
    );
    assert!(page.contains(&format!("path: data/{s1}/s1\n")), "{page}");
    let (s2, err, _) = add("s2");
    assert!(
        err.contains("bundle of 2 file(s) (700.0 kB, 400.0 kB of it already there)"),
        "the shared calibration frame is stored once: {err}"
    );
    assert_eq!(lab.run(&["validate"]).code, 0);

    // part of a bundle, then the rest
    let out = lab.run(&["data", "get", &s1, "--only", "frames/*"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains(&format!("{s1}: 2 file(s) under data/{s1}/s1 from local")),
        "{}",
        out.stderr
    );
    let under = lab.root.join(format!("data/{s1}/s1"));
    assert!(under.join("frames/t0002.tif").is_file() && !under.join("calib").exists());
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stdout
            .contains("2 of 5 here  local: whole, lab: -  (1 copy)"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", &s1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("2 of 5 file(s)") && out.stderr.contains("3 file(s) under"),
        "{}",
        out.stderr
    );
    for (s, rel, bytes) in files.iter().filter(|f| f.0 == "s1") {
        assert_eq!(&fs::read(under.join(rel)).unwrap(), bytes, "{s}/{rel}");
    }
    let out = lab.run(&["data", "get", &s1, "--only", "*.nothing"]);
    assert!(
        out.stderr
            .contains(&format!("{s1}: no file matches --only")),
        "{}",
        out.stderr
    );

    // pushed, s1 may leave local; the calibration frame stays, s2 names it
    assert_eq!(lab.run(&["data", "push", &s1, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stdout
            .contains("here  local: whole, lab: whole  (2 copies)"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "drop", &s1, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["data", "get", &s2, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{s2}/s2/calib/dark.tif"))).unwrap(),
        dark
    );

    // free takes the copies and the folders they leave; an edited file stays
    fs::write(under.join("acquisition notes.txt"), b"edited").unwrap();
    let out = lab.run(&["data", "free", &s1]);
    assert!(
        out.code != 0 && out.stderr.contains("acquisition notes.txt differs"),
        "{}",
        out.stderr
    );
    assert!(out.stderr.contains("4 file(s) under"), "{}", out.stderr);
    assert!(!under.join("frames").exists() && under.join("acquisition notes.txt").is_file());
    fs::remove_file(under.join("acquisition notes.txt")).unwrap();
    let out = lab.run(&["data", "get", &s1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("from local"),
        "pulled back from lab through local: {}",
        out.stderr
    );
    assert_eq!(lab.run(&["data", "free", &s1]).code, 0);
    assert!(!lab.root.join(format!("data/{s1}")).exists());

    // a manifest travels alone: reading it on a machine with an empty local fetches one
    // small xorb, not the session's last one
    fs::remove_dir_all(lab.root.join(".cache/data/yajna/store")).unwrap();
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stderr
            .contains("pulled 1 file(s) from lab: 1 xorb(s), ")
            && out.stderr.contains(" B\n"),
        "{}",
        out.stderr
    );
    assert!(
        out.stdout
            .contains("missing  local: 0 of 5 file(s), lab: whole  (1 copy)"),
        "{}",
        out.stdout
    );

    // a folder in the notebook keeps its path; a symlink is refused
    let inside = lab.root.join("raw/session");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("a.tif"), noise(10_000)).unwrap();
    let out = lab.run(&[
        "data",
        "add",
        inside.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab.read(&lab.path(&out)).contains("path: raw/session\n"));
    assert!(lab
        .read(&lab.root.join(".gitignore"))
        .contains("/raw/session\n"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(inside.join("a.tif"), inside.join("b.tif")).unwrap();
        let out = lab.run(&[
            "data",
            "add",
            inside.to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert!(
            out.code != 0 && out.stderr.contains("is a symlink"),
            "{}",
            out.stderr
        );
    }
}

#[test]
fn run_outputs_over_outputs_min_are_stored_data_get_run_brings_them_back_and_add_art_converts_a_path_page(
) {
    let v = git_lab();
    fill_experiments(&v.root);
    let lab_store = v.root.join(".cache/lab-store");
    fs::create_dir_all(v.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        v.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let mut cfg = v.read(&v.root.join("yajna.toml"));
    cfg.push_str("\n[data]\noutputs_min = \"100 kB\"\ngit_max = \"1 MB\"\n");
    fs::write(v.root.join("yajna.toml"), &cfg).unwrap();
    let mut x = 5u64;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    };

    // a run with a checkpoint in its directory, a log too small to store, and a model
    // under a recorded variable
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let run = v.path(&out);
    let id = run.file_stem().unwrap().to_str().unwrap().to_string();
    let dir = run.with_extension("");
    fs::create_dir_all(&dir).unwrap();
    let ckpt = noise(300_000);
    fs::write(dir.join("checkpoint.bin"), &ckpt).unwrap();
    fs::write(dir.join("train.log"), "loss 0.1\n").unwrap();
    let data = empty();
    let model = noise(200_000);
    fs::write(data.root.join("model.bin"), &model).unwrap();
    let env = [("VPI_DATA", data.root.to_str().unwrap())];
    let head = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--commit",
            &head,
            "--env",
            "VPI_DATA",
            "--outputs",
            dir.join("checkpoint.bin").to_str().unwrap(),
            dir.join("train.log").to_str().unwrap(),
            data.root.join("model.bin").to_str().unwrap(),
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("stored 2 output(s) in local (500.0 kB"),
        "{}",
        out.stderr
    );
    let page = v.read(&run);
    let rel_dir = dir
        .strip_prefix(&v.root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let block = |name: &str| {
        page.split(&format!("  - path: {name}\n"))
            .nth(1)
            .unwrap_or("")
            .lines()
            .take(2)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(
        block(&format!("{rel_dir}/checkpoint.bin")).contains("    xet: "),
        "{page}"
    );
    assert!(block("$VPI_DATA/model.bin").contains("    xet: "), "{page}");
    assert!(
        !block(&format!("{rel_dir}/train.log")).contains("xet"),
        "{page}"
    );
    assert!(v
        .read(&v.root.join(".gitignore"))
        .contains(&format!("/{rel_dir}/checkpoint.bin\n")));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = v.run(&["data", "status", &id]);
    assert!(
        out.stdout.contains(&format!(
            "{id}  2 output(s)  here  local: whole, lab: -  (1 copy)"
        )),
        "{}",
        out.stdout
    );

    // pushed, gone from disk, back from the store; a changed output is never written over
    assert_eq!(v.run(&["data", "push", &id, "--to", "lab"]).code, 0);
    assert_eq!(v.run(&["data", "drop", &id, "--from", "local"]).code, 0);
    fs::remove_file(dir.join("checkpoint.bin")).unwrap();
    fs::remove_file(data.root.join("model.bin")).unwrap();
    let out = v.run(&["data", "get", &id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains(&format!("{id}: 2 output(s) from local")),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read(dir.join("checkpoint.bin")).unwrap(), ckpt);
    assert_eq!(fs::read(data.root.join("model.bin")).unwrap(), model);
    fs::write(dir.join("checkpoint.bin"), b"a later run's").unwrap();
    let out = v.run(&["data", "get", &id]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("checkpoint.bin differs from the recorded output; kept"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read(dir.join("checkpoint.bin")).unwrap(),
        b"a later run's"
    );
    // on a machine whose VPI_DATA is elsewhere, the output goes there, not to the recorded path
    let elsewhere = empty();
    let out = v.run_with(
        &["data", "get", &id],
        None,
        &[("VPI_DATA", elsewhere.root.to_str().unwrap())],
    );
    assert!(
        out.stderr
            .contains(&format!("{id}: 1 output(s) from local")),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read(elsewhere.root.join("model.bin")).unwrap(), model);

    // result --outputs stores too
    let out = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--outputs",
            data.root.join("model.bin").to_str().unwrap(),
            "--env",
            "VPI_DATA",
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        v.read(&v.path(&out)).contains("    xet: "),
        "{}",
        v.read(&v.path(&out))
    );

    // --art: a store: path page whose file is in the repo, then one whose folder is elsewhere
    let art = |title: &str, path: &str, hash: &str| {
        let out = v.run(&["new", "artifact", title, "--project", "PRJ-0001"]);
        let page = v.path(&out);
        let text = v
            .read(&page)
            .replace("path: \"\"", &format!("path: {path:?}"))
            .replace("hash: null", &format!("hash: {hash}"));
        fs::write(&page, text).unwrap();
        (
            page.file_name().unwrap().to_string_lossy()[..19].to_string(),
            page,
        )
    };
    fs::create_dir_all(v.root.join("raw")).unwrap();
    let scan = noise(50_000);
    fs::write(v.root.join("raw/scan.bin"), &scan).unwrap();
    let sha = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&scan));
    let (wrong, _) = art(
        "Wrong",
        "raw/scan.bin",
        &format!("sha256:{}", "0".repeat(64)),
    );
    let out = v.run(&["data", "add", "--art", &wrong]);
    assert!(
        out.code != 0 && out.stderr.contains("does not match the page's hash"),
        "{}",
        out.stderr
    );
    let (a1, p1) = art("Scan", "raw/scan.bin", &format!("sha256:{sha}"));
    let out = v.run(&["data", "add", "--art", &a1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&p1);
    assert!(
        text.contains("store: xet\n")
            && text.contains("path: raw/scan.bin\n")
            && text.contains("kind: file\n")
            && text.contains("size: 50000\n"),
        "{text}"
    );
    assert!(v
        .read(&v.root.join(".gitignore"))
        .contains("/raw/scan.bin\n"));
    let (a2, p2) = art("E1c maps", "VPI_DATA/results/E1c (on oppy)", "null");
    let out = v.run(&["data", "add", "--art", &a2]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains(&format!("yajna data add --art {a2} <path>")),
        "{}",
        out.stderr
    );
    let out = v.run(&["data", "add", "--art", &a2, data.root.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&p2);
    let name = data.root.file_name().unwrap().to_str().unwrap();
    assert!(
        text.contains("kind: bundle\nfiles: 1\n")
            && text.contains(&format!("path: data/{a2}/{name}\n")),
        "{text}"
    );
    assert!(v
        .run(&["data", "add", "--art", &a2])
        .stderr
        .contains("in a data store already"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // step 8: a large file staged is caught before it is committed, and validate warns
    // about one in git
    fs::write(v.root.join("raw/big.bin"), noise(1_500_000)).unwrap();
    git(&v.root, &["add", "-f", "raw/big.bin"]);
    let out = v.run(&["data", "check", "--staged"]);
    assert_eq!(out.code, 1, "{}", out.stderr);
    assert!(
        out.stdout.contains(
            "raw/big.bin  1.5 MB  git rm --cached raw/big.bin && yajna data add raw/big.bin"
        ),
        "{}",
        out.stdout
    );
    assert!(
        out.stderr
            .contains("1 file(s) staged over [data] git_max (1000.0 kB)"),
        "{}",
        out.stderr
    );
    git(&v.root, &["commit", "-q", "-m", "big"]);
    assert_eq!(v.run(&["data", "check", "--staged"]).code, 0);
    assert_eq!(v.run(&["data", "check"]).code, 1);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .contains("warning: raw/big.bin is 1.5 MB in git, over [data] git_max"),
        "{}",
        out.stderr
    );
}
