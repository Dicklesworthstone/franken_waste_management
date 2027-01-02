//! BD-024. Resolve a locked §57.12 twin fixture or measure synthetic Appendix K cases.
#[path = "ka_select/synthetic.rs"]
mod synthetic;

use fwaste_core::refusal::{RefCode, Refusal};
use serde_json::json;
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;
use xtask::ka::{Fixture, Register};

fn select<'a>(register: &'a Register, args: &[String]) -> Result<Vec<Fixture<'a>>, Refusal> {
    let usage = || {
        Refusal::new(
            RefCode::Ref541,
            "expected --matrix or a twin KA id [revision]",
        )
    };
    let request = match args {
        [arg] if arg == "--matrix" => None,
        [id] => Some((id.as_str(), None)),
        [id, rev] => Some((id.as_str(), Some(rev.parse().map_err(|_| usage())?))),
        _ => return Err(usage()),
    };
    register.twin_fixtures(request)
}

fn execute(
    args: &[String],
    measured: &mut Vec<serde_json::Value>,
) -> Result<serde_json::Value, Refusal> {
    if let [option, id] = args
        && option == "--check-steps"
    {
        let mut log = String::new();
        io::stdin()
            .take(1_048_577)
            .read_to_string(&mut log)
            .map_err(|_| Refusal::new(RefCode::Ref531, "invalid step stream"))?;
        if log.len() > 1_048_576 || id.trim().is_empty() {
            return Err(Refusal::new(
                RefCode::Ref531,
                "oversized step stream or missing run id",
            ));
        }
        let steps = fwaste_verify::e2e::check_steps(&log, id)
            .map_err(|why| Refusal::new(RefCode::Ref531, why))?;
        return Ok(json!({"steps":steps}));
    }
    let register = Register::load(Path::new("."))?;
    if args == ["--assignments"] {
        return register.assignments_at(Path::new("."));
    }
    if let [option, rest @ ..] = args
        && matches!(
            option.as_str(),
            "--synthetic"
                | "--stream"
                | "--airspace"
                | "--domain"
                | "--route"
                | "--transfer"
                | "--value"
        )
    {
        let usage = || {
            Refusal::new(
                RefCode::Ref541,
                format!("expected {option} [KA-WST-id [revision]]"),
            )
        };
        let selected = match rest {
            [] => None,
            [id] => Some((id.as_str(), None)),
            [id, rev] => Some((id.as_str(), Some(rev.parse().map_err(|_| usage())?))),
            _ => return Err(usage()),
        };
        if option == "--synthetic" {
            synthetic::run(&register, selected, measured)?;
            return Ok(serde_json::Value::Array(std::mem::take(measured)));
        }
        if option == "--value" {
            register.check_value_answers(selected, |row| measured.push(row))?;
            return Ok(serde_json::Value::Array(std::mem::take(measured)));
        }
        let answers = match option.as_str() {
            "--domain" => register.domain_answers(selected),
            "--route" => register.route_answers(selected),
            "--stream" => register.stream_answers(selected),
            "--transfer" => register.transfer_answers(selected),
            _ => register.airspace_answers(selected),
        };
        return answers.map(serde_json::Value::Array);
    }
    Ok(json!(select(&register, args)?))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut measured = Vec::new();
    match execute(&args, &mut measured) {
        Ok(fixtures) => {
            println!("{fixtures}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            let mut failure = json!({"refusals":[{"code":error.code.code(),"why":error.cause}],
                                     "evidence":error.evidence,"next_actions":[error.next()]});
            if !measured.is_empty() {
                failure["answers"] = serde_json::Value::Array(measured);
            }
            println!("{failure}");
            ExitCode::from(error.exit().code())
        }
    }
}
