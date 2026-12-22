//! BD-030: the grammar against the whole generated registry, and its usage errors one by one.

use fwaste_cli::grammar::{
    self, Globals, ParseError, bind, check_reference, find, resolve, split_flag, split_globals,
    synopsis,
};
use fwaste_cli::verbs::VERBS;

fn argv(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn parse(s: &str) -> Result<grammar::Call, ParseError> {
    let (_, rest) = split_globals(&argv(s))?;
    let (v, used) = resolve(&rest)?;
    bind(v, &rest[used..])
}

#[test]
fn every_registered_verb_parses_from_its_own_synopsis() {
    assert!(VERBS.len() > 200, "{} verbs", VERBS.len());
    for v in VERBS {
        // A full call: its words, a value for every argument and every required flag.
        let mut call: Vec<String> = v.words.iter().map(|w| w.to_string()).collect();
        call.extend(v.args.iter().map(|a| format!("{a}-value")));
        for f in v.flags {
            let (name, value) = split_flag(f);
            if v.required.contains(&name) {
                call.push(name.to_string());
                if value.is_some() {
                    call.push("x".into());
                }
            }
        }
        let (rv, used) = resolve(&call).unwrap_or_else(|e| panic!("{}: {e:?}", v.id));
        assert_eq!(rv.id, v.id);
        let c = bind(rv, &call[used..]).unwrap_or_else(|e| panic!("{}: {e:?}", v.id));
        assert_eq!(c.args.len(), v.args.len());
        // Its synopsis, as robot-docs prints it, passes the prose check.
        check_reference(&synopsis(v)).unwrap_or_else(|e| panic!("{}: {e}", v.id));
    }
}

#[test]
fn bare_fwaste_is_triage_and_longest_words_win() {
    assert_eq!(parse("").unwrap().verb.id, "triage");
    assert_eq!(parse("--json").unwrap().verb.id, "triage");
    assert_eq!(parse("replay diff").unwrap().verb.id, "replay.diff");
    let r = parse("replay ./runs/r1").unwrap();
    assert_eq!(
        (r.verb.id, r.args.as_slice()),
        ("replay", &["./runs/r1".to_string()][..])
    );
    assert_eq!(
        parse("twin bench plan --index i --pin p --cards c --cards-pin q")
            .unwrap()
            .verb
            .id,
        "twin.bench.plan"
    );
    assert_eq!(
        parse("twin bench --index i --pin p --cards c --cards-pin q --province on")
            .unwrap()
            .flag("--province"),
        Some("on")
    );
    // A word where an argument goes is the argument: `ask <class>`.
    assert_eq!(
        parse("ask lever-screen").unwrap().args,
        vec!["lever-screen"]
    );
}

#[test]
fn global_flags_stand_anywhere_once() {
    let (g, rest) =
        split_globals(&argv("--json replay r --as-of 2027-01-01T00:00:00Z --plan")).unwrap();
    assert_eq!(
        g,
        Globals {
            json: true,
            plan: true,
            as_of: Some("2027-01-01T00:00:00Z".into()),
            commit: None,
            world: None,
            principal: None,
            mandate: None,
        }
    );
    let (gw, rest_w) = split_globals(&argv(
        "--world shadow --principal alice --mandate m.json replay r",
    ))
    .unwrap();
    assert_eq!(gw.world.as_deref(), Some("shadow"));
    assert_eq!(gw.principal.as_deref(), Some("alice"));
    assert_eq!(gw.mandate.as_deref(), Some("m.json"));
    assert_eq!(rest_w, argv("replay r"));
    assert_eq!(rest, argv("replay r"));
    let (g, _) = split_globals(&argv("--commit=sha256:ab replay r")).unwrap();
    assert_eq!(g.commit.as_deref(), Some("sha256:ab"));
    assert_eq!(
        split_globals(&argv("--json --json")).unwrap_err(),
        ParseError::Repeated {
            flag: "--json".into()
        }
    );
    assert_eq!(
        split_globals(&argv("replay r --as-of")).unwrap_err(),
        ParseError::MissingValue {
            flag: "--as-of".into()
        }
    );
    assert_eq!(
        split_globals(&argv("--plan=yes")).unwrap_err(),
        ParseError::NoValue {
            flag: "--plan".into()
        }
    );
}

#[test]
fn unknown_words_get_the_nearest_registered_word() {
    match parse("efect status k").unwrap_err() {
        ParseError::UnknownWord {
            word,
            after,
            did_you_mean,
            ..
        } => {
            assert_eq!(
                (word.as_str(), after.len(), did_you_mean),
                ("efect", 0, Some("effect"))
            );
        }
        e => panic!("{e:?}"),
    }
    match parse("effect stats k").unwrap_err() {
        ParseError::UnknownWord {
            did_you_mean,
            after,
            ..
        } => {
            assert_eq!(
                (did_you_mean, after),
                (Some("status"), vec!["effect".to_string()])
            );
        }
        e => panic!("{e:?}"),
    }
    // Past a verb that takes no argument but has longer siblings, a stray word is a typo, not a value.
    match parse("twin bench pla").unwrap_err() {
        ParseError::UnknownWord { did_you_mean, .. } => assert_eq!(did_you_mean, Some("plan")),
        e => panic!("{e:?}"),
    }
    match parse("robot-docs verb").unwrap_err() {
        ParseError::Incomplete { expected, .. } => assert_eq!(expected, vec!["list", "plan"]),
        e => panic!("{e:?}"),
    }
    match parse("qqqqqqq").unwrap_err() {
        ParseError::UnknownWord {
            did_you_mean,
            expected,
            ..
        } => {
            assert_eq!(did_you_mean, None);
            assert!(expected.contains(&"replay") && expected.contains(&"robot-docs"));
        }
        e => panic!("{e:?}"),
    }
}

#[test]
fn every_usage_error_names_what_to_change() {
    let replay = find(&["replay"]).unwrap();
    let cases = [
        ("replay", ParseError::MissingArg { arg: "run" }, "add <run>"),
        (
            "replay a b",
            ParseError::ExtraArg { value: "b".into() },
            "unexpected argument `b`",
        ),
        (
            "replay a --as-known",
            ParseError::UnknownFlag {
                flag: "--as-known".into(),
                did_you_mean: Some("--as-known-at"),
            },
            "did you mean --as-known-at?",
        ),
        (
            "replay a --as-known-at",
            ParseError::MissingValue {
                flag: "--as-known-at".into(),
            },
            "--as-known-at needs a value",
        ),
        (
            "replay a --as-known-at t --as-known-at u",
            ParseError::Repeated {
                flag: "--as-known-at".into(),
            },
            "more than once",
        ),
    ];
    for (line, want, says) in cases {
        let got = parse(line).unwrap_err();
        assert_eq!(got, want, "{line}");
        let m = got.message(Some(replay));
        assert!(m.contains(says), "{line}: {m}");
        assert!(
            m.contains("fwaste replay <run> [--as-known-at <t>]") || m.contains("more than once"),
            "{m}"
        );
    }
    // Inline values bind like separate ones.
    assert_eq!(
        parse("replay a --as-known-at=t")
            .unwrap()
            .flag("--as-known-at"),
        Some("t")
    );
    assert_eq!(
        parse("robot-docs verb list --milestone").unwrap_err(),
        ParseError::MissingValue {
            flag: "--milestone".into()
        }
    );
}
