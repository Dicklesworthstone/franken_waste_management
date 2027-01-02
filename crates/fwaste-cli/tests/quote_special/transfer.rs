//! Reopen a reviewed card without the author's directories or credentials.
use super::*;
use std::fs;

const PROFILE: &str = "reviewed offer.json";
const GRANT: &str = "local approval.json";
const CUT: &str = "2025-12-31T23:59:59Z";

fn printed(env: &Envelope) -> Vec<&str> {
    let action = &env.next_actions[0];
    assert_eq!(action.kind, NextActionKind::Cmd);
    assert_eq!(action.argv[0], "fwaste");
    action.argv[1..].iter().map(String::as_str).collect()
}

fn grant(d: &Scratch, quarantine: bool) {
    fs::write(d.0.join(GRANT),json!({
        "id":"mandate.review","desk":"disposal","world":"shadow","principal":"buyer",
        "allowed_verbs":["quote.special"],"exposure_limits":[],"expires_at_secs":4_102_444_800i64,
        "granted_by":"charter.lead","policy_id":"policy.quote","policy_quarantined":quarantine
    }).to_string()).unwrap();
}

#[test]
fn transfer_keeps_prices_and_advice_and_preserves_the_actual_reviewed_file() {
    let sender = fresh("origin");
    let guest = fresh("buyer");
    let file = guest.0.join(PROFILE);
    let profile = e124().to_string();
    fs::write(sender.0.join(PROFILE), &profile).unwrap();
    let mut args = vec!["quote", "special", "--profile", PROFILE, "--as-of", CUT];
    let (exit, expected, _) = run("origin-card", &sender, &args);
    assert_eq!(exit, 0);
    args.extend(["--portable", "--plan"]);
    let (exit, review, _) = run("origin-preview", &sender, &args);
    assert_eq!(exit, 0);
    let action = printed(&review);
    let details = &review.result.as_ref().unwrap()["plan"];
    assert_eq!(details["commit_supported"], false);
    let pin = details["read_pin"].as_str().unwrap();
    assert!(action.windows(2).any(|p| p == ["--read-pin", pin]));
    assert!(action.windows(2).any(|p| p == ["--as-of", CUT]));
    assert!(action.windows(2).any(|p| p == ["--profile", PROFILE]));
    assert!(
        !action
            .iter()
            .any(|s| s.contains('/') || matches!(*s, "--portable" | "--plan" | "--commit"))
    );
    assert_eq!(review.next_actions[1..], expected.next_actions);
    assert!(review.plan_digest.is_none() && review.receipts.is_empty());
    assert_eq!(run("before-profile", &guest, &action).0, 5);
    fs::write(&file, &profile).unwrap();
    let (exit, reopened, _) = run("after-profile", &guest, &action);
    assert_eq!(exit, 0);
    assert_eq!(reopened, expected);
    // Whitespace leaves the numerical card unchanged but changes the reviewed bytes.
    fs::write(&file, format!("{profile}\n")).unwrap();
    assert_eq!(run("numerically-equal", &guest, &args[..6]).1, expected);
    let (exit, changed, _) = run("different-offer-bytes", &guest, &action);
    assert_eq!(exit, 8);
    assert!(changed.result.is_none() && changed.receipts.is_empty());
    assert_eq!(changed.refusals[0].code, "FWASTE-REF-530");
    let retry = printed(&changed);
    assert!(
        retry.contains(&"--portable")
            && retry.contains(&"--plan")
            && !retry.contains(&"--read-pin")
    );
    let (exit, updated, _) = run("review-changed-profile", &guest, &retry);
    assert_eq!(exit, 0);
    assert_ne!(updated.result.as_ref().unwrap()["plan"]["read_pin"], pin);
    assert_eq!(
        run("new-file-authorized", &guest, &printed(&updated)).1,
        expected
    );
    let mut denied = e124();
    denied.as_object_mut().unwrap().remove("determination");
    fs::write(&file, denied.to_string()).unwrap();
    let (exit, denial, _) = run("no-acceptance", &guest, &action);
    assert_eq!(exit, 3);
    assert_eq!(denial.refusals[0].code, "FWASTE-REF-808");
    fs::write(&file, &profile).unwrap();
    assert_eq!(run("offer-restored", &guest, &action).1, expected);
}

#[test]
fn the_imported_quote_respects_the_grant_and_the_actual_annual_volume() {
    let a = fresh("terms");
    let b = fresh("authority");
    for d in [&a, &b] {
        fs::write(d.0.join(PROFILE), e124().to_string()).unwrap();
        grant(d, false);
    }
    let args = [
        "--world",
        "shadow",
        "--principal",
        "buyer",
        "--mandate",
        GRANT,
        "quote",
        "special",
        "--profile",
        PROFILE,
        "--annual-cy",
        "1000000",
        "--portable",
        "--plan",
    ];
    let (rc, plan, _) = run("portable-annual", &a, &args);
    assert_eq!(rc, 0, "{plan:?}");
    let cmd = printed(&plan);
    for pair in [
        ["--as-of", plan.as_of.as_str()],
        ["--world", "shadow"],
        ["--mandate", GRANT],
        ["--principal", "buyer"],
        ["--annual-cy", "1000000"],
    ] {
        assert!(cmd.windows(2).any(|w| w == pair));
    }
    let (rc, read, _) = run("year-import", &b, &cmd);
    assert_eq!(rc, 0, "{read:?}");
    assert_eq!(read.as_of, plan.as_of);
    let mut expected = plan.result.as_ref().unwrap().clone();
    expected.as_object_mut().unwrap().remove("plan");
    assert_eq!(read.result, Some(expected));
    let mut changed = cmd.clone();
    let pos = changed
        .iter()
        .position(|arg| *arg == "--annual-cy")
        .unwrap();
    changed.drain(pos..pos + 2);
    let (exit, stale, _) = run("different-basis", &b, &changed);
    assert_eq!(exit, 8);
    assert_eq!(stale.refusals[0].code, "FWASTE-REF-530");
    grant(&b, true);
    let (exit, withdrawn, _) = run("revoked-quote", &b, &cmd);
    assert_eq!(exit, 7);
    assert_eq!(withdrawn.refusals[0].code, "FWASTE-REF-306");
    assert!(withdrawn.result.is_none());
}

#[test]
fn no_author_paths_or_implicit_portable_exports() {
    let d = fresh("paths");
    let absolute = d.0.join(PROFILE);
    fs::write(&absolute, e124().to_string()).unwrap();
    for (i, name) in [
        absolute.to_str().unwrap(),
        "../outside",
        "nested/source.json",
        r"C:\owner\profile",
        "./here",
        "..",
        "<missing>",
    ]
    .iter()
    .enumerate()
    {
        let args = [
            "quote",
            "special",
            "--profile",
            name,
            "--portable",
            "--plan",
        ];
        let (rc, env, _) = run(&format!("nonportable-{i}"), &d, &args);
        assert_eq!(rc, 2);
        assert!(
            env.next_actions
                .iter()
                .all(|a| a.kind == NextActionKind::Human)
        );
    }
    let args = [
        "quote",
        "special",
        "--profile",
        PROFILE,
        "--portable",
        "--plan",
        "--mandate",
        "../outside",
    ];
    assert_eq!(run("foreign-grant", &d, &args).0, 2);
    assert_eq!(run("need-plan", &d, &args[..5]).0, 2);
}

#[cfg(unix)]
#[test]
fn a_portable_quote_needs_its_own_profile_and_grant() {
    use std::os::unix::fs::symlink;
    let sender = fresh("linked-source");
    let profile = e124().to_string();
    fs::write(sender.0.join(PROFILE), &profile).unwrap();
    grant(&sender, false);
    let local = [
        "--world",
        "shadow",
        "--principal",
        "buyer",
        "--mandate",
        GRANT,
        "quote",
        "special",
        "--profile",
        PROFILE,
        "--as-of",
        CUT,
    ];
    let mut preview = local.to_vec();
    preview.extend(["--portable", "--plan"]);
    let (code, plan, _) = run("ordinary-source", &sender, &preview);
    assert_eq!(code, 0, "{plan:?}");
    let action = printed(&plan);
    for (i, linked) in [PROFILE, GRANT].into_iter().enumerate() {
        let guest = fresh("linked-recipient");
        for name in [PROFILE, GRANT] {
            let src = sender.0.join(name);
            let dest = guest.0.join(name);
            if name == linked {
                symlink(src, dest).unwrap();
            } else {
                fs::copy(src, dest).unwrap();
            }
        }
        // Ordinary local reads may use links to the user's own files.
        assert_eq!(run(&format!("local-{i}"), &guest, &local).0, 0);
        for (phase, args) in [("preview", &preview), ("reopen", &action)] {
            let (rc, reply, _) = run(&format!("linked-{i}-{phase}"), &guest, args);
            assert_eq!(rc, 5, "{reply:?}");
            assert!(reply.result.is_none() && reply.receipts.is_empty());
            assert_eq!(reply.principal.as_deref(), Some("buyer"));
            assert_eq!(reply.next_actions.len(), 1);
            assert_eq!(reply.next_actions[0].kind, NextActionKind::Human);
            assert!(reply.next_actions[0].why.contains("regular file"));
            assert!(
                !reply.next_actions[0]
                    .why
                    .contains(sender.0.to_str().unwrap())
            );
        }
        fs::rename(guest.0.join(linked), guest.0.join("original-link")).unwrap();
        fs::copy(sender.0.join(linked), guest.0.join(linked)).unwrap();
        assert_eq!(run(&format!("imported-{i}"), &guest, &action).0, 0);
    }
}
