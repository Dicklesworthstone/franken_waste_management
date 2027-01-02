//! Exercise the real runner at both sides of the capture read. The tiny
//! files below test byte custody only and cannot pass the capture gate.
use super::*;

const DATA: &str = "GATE-DATA-01";
const WARC: &str = "evidence/bootstrap/BD-000/WARC.sha256";
const BUNDLE: &str = "evidence/bootstrap/BD-000/MANIFEST.sha256";
const SCRIPT: &str = "tests/e2e/gate-data-01/bd-000.sh";
const FIRST: &str = "data/week1/test-run/warc/part.warc.gz";

fn registration() -> Value {
    json!({"id":"gate:GATE-DATA-01","gate":DATA,"class":"cap","milestone":"Week 1","rung":"SC",
        "inputs":[BUNDLE, WARC], "argv":["bash",SCRIPT,"test-run"],"timeout_secs":30})
}

fn prepare(repo: &Path, program: &str) -> String {
    let mut manifest = String::new();
    for dir in ["warc", "warc-t3-isolated"] {
        for suffix in ["warc.gz", "cdx"] {
            let name = format!("data/week1/test-run/{dir}/part.{suffix}");
            let file = repo.join(&name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let content = format!("{dir}-{suffix}");
            std::fs::write(&file, &content).unwrap();
            manifest.push_str(&format!(
                "{:x}  {name}\n",
                Sha256::digest(content.as_bytes())
            ));
        }
    }
    let bundle = format!("{:x}  WARC.sha256\n", Sha256::digest(manifest.as_bytes()));
    repo_with(
        repo,
        &[(WARC, &manifest), (BUNDLE, &bundle), (SCRIPT, program)],
    );
    assert!(git(repo, &["ls-files", "data"]).is_empty());
    manifest
}

fn plan(repo: &Path, home: &Path, exit: i32, refusal: Option<&str>) -> Value {
    let (env, code) = cli_run(&[
        "gate",
        DATA,
        "--repo",
        repo.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
        "--plan",
    ]);
    assert_eq!(code, exit, "{env}");
    if let Some(r) = refusal {
        assert_eq!(env["refusals"][0]["code"], r);
        assert_eq!(env["refusals"][0]["next"], env["next_actions"][0]);
        assert!(!env["next_actions"].as_array().unwrap().is_empty());
        assert!(env["plan_digest"].is_null());
    }
    env
}

#[test]
fn day_one_names_only_the_verified_retained_inputs() {
    let started = Instant::now();
    let d = scratch("day-one");
    let repo = d.join("repo");
    let hd = d.join("home");
    let manifest = prepare(
        &repo,
        include_str!("../../../../tests/e2e/gate-data-01/bd-000.sh"),
    );
    home_with(&hd, vec![registration()]);
    let ok = plan(&repo, &hd, 0, None);
    let capture = &ok["result"]["retained_capture"];
    assert_eq!(capture["manifest"], WARC);
    assert_eq!(capture["files"], 4);
    let total = [
        "warc-warc.gz",
        "warc-cdx",
        "warc-t3-isolated-warc.gz",
        "warc-t3-isolated-cdx",
    ]
    .iter()
    .map(|s| s.len())
    .sum::<usize>();
    assert_eq!(capture["bytes"], total);
    assert_eq!(
        capture["sha256"],
        format!("{:x}", Sha256::digest(manifest.as_bytes()))
    );
    assert!(!ok.to_string().contains(repo.to_str().unwrap()));
    assert_eq!(ok["result"]["executed"], false);
    // A different manifest in the source working tree is not the one selected.
    std::fs::write(repo.join(WARC), "not committed").unwrap();
    assert_eq!(plan(&repo, &hd, 0, None)["plan_digest"], ok["plan_digest"]);
    for (label, field, value) in [
        ("no-manifest", "inputs", json!([BUNDLE])),
        (
            "fetch",
            "argv",
            json!(["python3", "tools/week1_capture/capture.py", "test-run"]),
        ),
        ("escape", "argv", json!(["bash", SCRIPT, "../test-run"])),
    ] {
        let dir = d.join(label);
        let mut command = registration();
        command[field] = value;
        home_with(&dir, vec![command]);
        plan(&repo, &dir, 7, Some("FWASTE-REF-539"));
    }
    let file = repo.join(FIRST);
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, vec![0; bytes.len()]).unwrap();
    plan(&repo, &hd, 8, Some("FWASTE-REF-530"));
    std::fs::write(&file, &bytes).unwrap();
    let saved = d.join("saved");
    std::fs::rename(&file, &saved).unwrap();
    plan(&repo, &hd, 5, Some("FWASTE-REF-253"));
    std::os::unix::fs::symlink(&saved, &file).unwrap();
    plan(&repo, &hd, 8, Some("FWASTE-REF-530"));
    std::fs::rename(&file, d.join("link")).unwrap();
    std::fs::rename(&saved, &file).unwrap();
    let extra = file.with_file_name("another.warc.gz");
    std::fs::write(&extra, bytes).unwrap();
    plan(&repo, &hd, 8, Some("FWASTE-REF-530"));
    std::fs::rename(&extra, d.join("extra")).unwrap();
    assert_eq!(plan(&repo, &hd, 0, None)["plan_digest"], ok["plan_digest"]);

    let first = manifest.lines().next().unwrap();
    for (case, data) in [
        ("repeat", format!("{manifest}{first}\n")),
        ("wrong-run", manifest.replace("/test-run/", "/another/")),
        (
            "unpaired",
            manifest.lines().skip(1).collect::<Vec<_>>().join("\n"),
        ),
        (
            "crossed",
            manifest.replace("warc/part.", "warc/../warc/part."),
        ),
        ("empty", String::new()),
    ] {
        let bundle = format!("{:x}  WARC.sha256\n", Sha256::digest(data.as_bytes()));
        std::fs::write(repo.join(WARC), data).unwrap();
        std::fs::write(repo.join(BUNDLE), bundle).unwrap();
        git(&repo, &["commit", "-qam", case]);
        plan(&repo, &hd, 8, Some("FWASTE-REF-530"));
    }
    step(
        "day_one_names_only_the_verified_retained_inputs",
        started,
        0,
        &serde_json::to_vec(&ok).unwrap(),
    );
}

#[test]
fn changed_archive_stops_signing_even_after_the_command_exits_zero() {
    let started = Instant::now();
    let d = scratch("moving-day-one");
    let repo = d.join("repo");
    let hd = d.join("home");
    // Deliberate fault injection in the synthetic repository. The command
    // actually writes a same-size replacement outside its clean checkout.
    let program = format!(
        r#"set -eu
test ! -e data
f="$FWASTE_WEEK1_SOURCE/{FIRST}"
test "$(cat "$f")" = "warc-warc.gz"
printf %s warc-SWAP.gz > "$f"
echo replaced
"#
    );
    prepare(&repo, &program);
    home_with(&hd, vec![registration()]);
    let ok = plan(&repo, &hd, 0, None);
    let out = d.join("denied");
    let (env, code) = cli_run(&[
        "gate",
        DATA,
        "--repo",
        repo.to_str().unwrap(),
        "--home",
        hd.to_str().unwrap(),
        "--candidate",
        ok["plan_digest"].as_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 8, "{env}");
    assert_eq!(env["refusals"][0]["code"], "FWASTE-REF-530");
    assert_eq!(std::fs::read(repo.join(FIRST)).unwrap(), b"warc-SWAP.gz");
    let log = std::fs::read_to_string(out.join(LOG)).unwrap();
    assert!(log.ends_with("replaced\n"));
    assert!(!log.contains(repo.to_str().unwrap()));
    assert!(!out.join(RECORD).exists());
    step(
        "changed_archive_stops_signing_even_after_the_command_exits_zero",
        started,
        0,
        log.as_bytes(),
    );
}
