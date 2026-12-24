//! Check executable examples with the CLI's argument binder. Only split the
//! documented shell syntax. Never evaluate variables or run a command here.
use fwaste_cli::grammar::{self, ParseError};

pub fn bind(argv: &[String]) -> Result<(), ParseError> {
    assert_eq!(argv.first().map(String::as_str), Some("fwaste"));
    let (_, rest) = grammar::split_globals(&argv[1..])?;
    let (verb, consumed) = grammar::resolve(&rest)?;
    grammar::bind(verb, &rest[consumed..]).map(|_| ())
}

/// Keep prose and synopsis notation separate from instructions a reader can paste.
pub fn check(source: &str, number: usize, command: &str) -> Result<(), String> {
    let mut lines = source.lines().skip(number - 1);
    let first = lines.next().unwrap().trim().trim_start_matches("$ ");
    if first != command {
        return grammar::check_reference(command);
    }
    let mut joined = first.to_owned();
    while joined.ends_with('\\') {
        joined.pop();
        joined.push_str(lines.next().ok_or("missing continued line")?);
    }
    for argv in invocations(&joined)? {
        bind(&argv).map_err(|err| format!("{argv:?}: {}", err.message(None)))?;
    }
    Ok(())
}

fn invocations(line: &str) -> Result<Vec<Vec<String>>, String> {
    let mut commands = Vec::new();
    let mut args = Vec::new();
    let mut input = line.chars().peekable();
    let mut redirect = false;
    while let Some(&c) = input.peek() {
        match c {
            '#' => break,
            '|' | '&' | ';' => {
                if redirect {
                    return Err("missing redirection path".into());
                }
                if args.first().is_some_and(|s| s == "fwaste") {
                    commands.push(std::mem::take(&mut args));
                }
                args.clear();
                input.next();
            }
            '>' | '<' => {
                if redirect {
                    return Err("missing redirection path".into());
                }
                input.next();
                if c == '>' {
                    input.next_if_eq(&'>');
                }
                redirect = true;
            }
            _ if c.is_whitespace() => {
                input.next();
            }
            _ => {
                let mut word = String::new();
                let mut quote = None;
                while let Some(&ch) = input.peek() {
                    if quote.is_none() && (ch.is_whitespace() || "|&;><".contains(ch)) {
                        break;
                    }
                    input.next();
                    if quote == Some(ch) {
                        quote = None;
                    } else if quote.is_none() && matches!(ch, '"' | '\'') {
                        quote = Some(ch);
                    } else if ch == '\\' && quote != Some('\'') {
                        word.push(input.next().ok_or("unfinished escape")?);
                    } else {
                        word.push(ch);
                    }
                }
                if quote.is_some() {
                    return Err("unterminated quote".into());
                }
                if !redirect {
                    args.push(word);
                }
                redirect = false;
            }
        }
    }
    if redirect {
        return Err("missing redirection path".into());
    }
    if args.first().is_some_and(|s| s == "fwaste") {
        commands.push(args);
    }
    if commands.is_empty() {
        return Err("expected a shell invocation".into());
    }
    Ok(commands)
}

#[test]
fn words_survive_quotes_and_operators_do_not_consume_flags() {
    let shell = r#"fwaste --principal "a & b" --plan forecast register --run x --record "a > b" > "$file" && fwaste robot-docs units | jq .result"#;
    let args = invocations(shell).unwrap();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0][2], "a & b");
    assert_eq!(args[0][9], "a > b");
    assert_eq!(args[1], ["fwaste", "robot-docs", "units"]);
    check(shell, 1, shell).unwrap();
    for bad in [
        "fwaste robot-docs units > out --bogus",
        "fwaste robot-docs units && fwaste robot-docs verb lst",
        "fwaste quote special --profile 'unfinished",
        "fwaste quote special --profile p >",
        "fwaste quote special --profile p unexpected | jq .",
        "fwaste --principal --plan forecast register --run r --record x",
        "fwaste units convert --from 133.5 kg --to 'm3 loose'",
        "fwaste quote special \\",
    ] {
        assert!(check(bad, 1, bad).is_err(), "{bad}");
    }
    let first = "fwaste --json quote special \\";
    check(&format!("{first}\n  --profile 'a b' | jq ."), 1, first).unwrap();
    assert!(check(&format!("{first}\n  --profile a --typo"), 1, first).is_err());
}
