#![forbid(unsafe_code)]
//! Built on the Cli-craft 0.6.0 client template (Apache-2.0). Dispatch into the linked
//! Rust engine, without spawning another executable or requiring a local manifest.
//! DocPress holds no credentials and anchors edits on exact text, so nothing is redacted.
use docpress_core::model::DocPressError;
use serde_json::{json, Value};
use std::path::Path;
use std::{collections::BTreeMap, env, io::Read};

const NAME: &str = "docpress";

#[derive(Debug)]
struct CliError {
    exit: i32,
    code: String,
    category: &'static str,
    message: String,
    hint: String,
    next_actions: Vec<String>,
    details: Option<Value>,
}

impl CliError {
    fn new(exit: i32, code: &str, category: &'static str, message: &str) -> Self {
        Self {
            exit,
            code: code.to_owned(),
            category,
            message: message.to_owned(),
            hint: format!("Run '{NAME} schema' or '{NAME} --help' to inspect valid usage."),
            next_actions: vec![format!("{NAME} schema")],
            details: None,
        }
    }

    fn with_hint(mut self, hint: &str) -> Self {
        self.hint = hint.to_owned();
        self
    }

    fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }
}

type Result<T> = std::result::Result<T, CliError>;
const PATH_HINT: &str = "Check the path. Relative paths start at the current folder.";

fn usage(code: &str, msg: &str) -> CliError {
    CliError::new(2, code, "usage", msg)
}
fn invalid(s: &str) -> CliError {
    CliError::new(3, "INVALID_INPUT", "validation", s)
}
fn invalid_code(code: &str, msg: &str) -> CliError {
    CliError::new(3, code, "validation", msg)
}
fn not_found_err(code: &str, msg: &str) -> CliError {
    CliError::new(6, code, "not_found", msg)
}
fn failure(s: &str) -> CliError {
    CliError::new(1, "OPERATIONAL_ERROR", "operational", s)
}
fn budget_error(min: usize) -> CliError {
    invalid_code(
        "OUTPUT_BUDGET_TOO_SMALL",
        &format!("--max-bytes must allow at least {min} bytes for this operation"),
    )
    .with_hint("Raise --max-bytes or use --full.")
}

fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        s.to_owned()
    } else {
        v.to_string()
    }
}
fn catalog() -> Result<Value> {
    serde_json::from_str(include_str!("../../../commands.json"))
        .map_err(|_| failure("invalid embedded catalog"))
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    #[default]
    Json,
    Ndjson,
}

#[derive(Default)]
struct Options {
    flags: BTreeMap<String, Option<String>>,
    rest: Vec<String>,
    dry: bool,
    yes: bool,
    help: bool,
    version: bool,
    describe: bool,
    verbose: bool,
    quiet: bool,
    fields: Option<String>,
    bytes: Option<usize>,
    full: bool,
    page: Option<usize>,
    offset: usize,
    search: Option<String>,
    items_path: Option<String>,
    result_file: Option<String>,
    completion: Option<Value>,
    format: OutputFormat,
    params: Option<String>,
    stdin: bool,
}

fn parse(args: Vec<String>) -> Result<(String, Options)> {
    let mut opts = Options::default();
    let mut cmd = vec![];
    let mut iter = args.into_iter().peekable();
    while let Some(arg) = iter.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(String::from)
                // Leave the next option in place: `--ocr --dry-run` must stay a preview.
                .or_else(|| iter.next_if(|v| !v.starts_with("--")))
                .ok_or_else(|| {
                    usage(
                        "MISSING_VALUE",
                        &format!("missing value for {key} (use = for values starting with --)"),
                    )
                })
        };
        if inline.is_some()
            && matches!(
                key,
                "--json"
                    | "--dry-run"
                    | "--yes"
                    | "--describe"
                    | "--stdin"
                    | "--no-input"
                    | "--help"
                    | "--version"
                    | "--verbose"
                    | "--quiet"
                    | "--full"
            )
        {
            return Err(usage(
                "UNEXPECTED_VALUE",
                &format!("unexpected value for {key}"),
            ));
        }
        match key {
            "--" => {
                opts.rest = iter.collect();
                break;
            }
            "--json" => opts.format = OutputFormat::Json,
            "--no-input" => {}
            "--dry-run" => opts.dry = true,
            "--yes" => opts.yes = true,
            "--help" | "-h" => opts.help = true,
            "--describe" => opts.describe = true,
            "--verbose" | "-v" => opts.verbose = true,
            "--quiet" | "-q" => opts.quiet = true,
            "--version" | "-V" => opts.version = true,
            "--full" => opts.full = true,
            "--fields" => opts.fields = Some(value()?),
            "--search" => opts.search = Some(value()?),
            "--items-path" => opts.items_path = Some(value()?),
            "--result-file" => opts.result_file = Some(value()?),
            "--format" => {
                let raw = value()?.to_ascii_lowercase();
                opts.format = match raw.as_str() {
                    "json" => OutputFormat::Json,
                    "ndjson" => OutputFormat::Ndjson,
                    _ => {
                        return Err(invalid_code(
                            "INVALID_FORMAT",
                            "supported formats: json, ndjson",
                        ))
                    }
                };
            }
            "--max-bytes" => {
                opts.bytes = Some(
                    value()?
                        .parse()
                        .map_err(|_| invalid("invalid byte limit"))?,
                )
            }
            "--page-size" | "--limit" => {
                opts.page = Some(value()?.parse().map_err(|_| invalid("invalid page size"))?)
            }
            "--offset" => opts.offset = value()?.parse().map_err(|_| invalid("invalid offset"))?,
            "--params" => opts.params = Some(value()?),
            "--stdin" => opts.stdin = true,
            _ if key.starts_with("--") => {
                let given = value().ok();
                if opts
                    .flags
                    .insert(key[2..].replace('_', "-"), given)
                    .is_some()
                {
                    return Err(invalid("duplicate option"));
                }
            }
            _ if key.starts_with('-') => {
                return Err(usage("UNKNOWN_OPTION", &format!("unknown option {key}")))
            }
            _ => cmd.push(arg),
        }
    }
    Ok((cmd.join(" "), opts))
}

fn check_unknown_flags(opts: &Options) -> Result<()> {
    if let Some(flag) = opts.flags.keys().next() {
        return Err(usage("UNKNOWN_OPTION", &format!("unknown option --{flag}")));
    }
    Ok(())
}

/// Read `@file` for structured input.
fn structured(raw: &str) -> Result<Value> {
    let text = match raw.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|_| invalid(&format!("cannot read --params from file '{path}'")))?,
        None => raw.to_owned(),
    };
    serde_json::from_str(&text).map_err(|_| invalid("expected JSON parameters"))
}

fn input(op: &Value, opts: &Options) -> Result<Value> {
    if !opts.rest.is_empty() {
        return Err(invalid("unexpected trailing arguments"));
    }
    if (opts.stdin as usize + opts.params.is_some() as usize + (!opts.flags.is_empty()) as usize)
        > 1
    {
        return Err(invalid("choose flags, --params or --stdin"));
    }
    let mut params = if opts.stdin {
        let mut data = Vec::new();
        std::io::stdin()
            .take(16777217)
            .read_to_end(&mut data)
            .map_err(|_| failure("stdin read failed"))?;
        if data.len() > 16777216 {
            return Err(invalid("stdin exceeds 16 MiB"));
        }
        serde_json::from_slice(&data).map_err(|_| invalid("expected JSON on stdin"))?
    } else if let Some(s) = &opts.params {
        structured(s)?
    } else {
        json!({})
    };
    if !params.is_object() {
        return Err(invalid("expected a JSON object"));
    }
    for (flag, raw) in &opts.flags {
        let key = op["flags"]
            .get(flag)
            .and_then(Value::as_str)
            .ok_or_else(|| usage("UNKNOWN_OPTION", &format!("unknown option --{flag}")))?;
        let ty = &op["input_schema"]["properties"][key]["type"];
        params[key] = match raw {
            None if ty == "boolean" => json!(true),
            None => {
                return Err(usage(
                    "MISSING_VALUE",
                    &format!("missing value for --{flag} (use = for values starting with --)"),
                ))
            }
            Some(raw) if ty == "string" => json!(raw),
            Some(raw) => {
                serde_json::from_str(raw).map_err(|_| invalid(&format!("--{flag} expects {ty}")))?
            }
        };
    }
    if let Some(defaults) = op["defaults"].as_object() {
        for (k, v) in defaults {
            if params.get(k).is_none() {
                params[k] = v.clone();
            }
        }
    }
    // The app manifest contains only scalar inputs. Preserve their JSON types
    // until validation is complete, then bind to the existing engine arguments.
    let props = &op["input_schema"]["properties"];
    for (key, value) in params.as_object().unwrap() {
        let p = &props[key];
        let valid = match string(&p["type"]) {
            "integer" => value.is_u64(),
            "number" => value.is_number(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        if !valid
            || p["enum"]
                .as_array()
                .is_some_and(|choices| !choices.contains(value))
        {
            return Err(invalid(&format!(
                "invalid parameter or value '{key}'. Check {NAME} schema {}",
                string(&op["command"])
            )));
        }
    }
    for key in op["input_schema"]["required"].as_array().unwrap() {
        if params.get(string(key)).is_none() {
            return Err(invalid(&format!("missing --{}", string(key))));
        }
    }
    if let Some(target) = params["target"].as_f64() {
        if !(0.0..=100.0).contains(&target) {
            return Err(invalid("target must be between 0 and 100"));
        }
    }
    for key in op["paths"].as_array().unwrap() {
        if let Some(value) = params.get(string(key)) {
            let name = string(value);
            if name.is_empty()
                || name.chars().any(char::is_control)
                || Path::new(name)
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(invalid_code("PATH_TRAVERSAL_BLOCKED", "unsafe file path"));
            }
        }
    }
    Ok(params)
}

fn is_read_only(op: &Value) -> bool {
    op["annotations"]["readOnlyHint"] == true
}

fn descriptor(op: &Value) -> Value {
    let destructive = op["destructive"] == true;
    let cmd = string(&op["command"]);
    let read_only = is_read_only(op);
    let example = if op["input_schema"]["required"]
        .as_array()
        .is_some_and(|r| !r.is_empty())
    {
        format!("{NAME} {cmd} --params '{{...}}' --dry-run --json")
    } else {
        format!("{NAME} {cmd} --dry-run --json")
    };
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "standard": "agent-first-cli-2026",
        "command": op["command"],
        "summary": op["summary"],
        "input_schema": op["input_schema"],
        "output_schema": {"type": ["object", "array"]},
        "flags": op["flags"],
        "destructive": op["destructive"],
        "passthrough": false,
        "annotations": {
            "read_only": read_only,
            "destructive": op["destructive"],
            "idempotent": read_only,
            "requires_confirmation": destructive,
            "open_world": false,
        },
        "exit_codes": {
            "0": "success",
            "1": "operational error",
            "2": "usage error",
            "3": "validation or confirmation error",
            "4": "authentication error",
            "5": "transient error",
            "6": "not found",
        },
        "input_examples": [example],
        "next_actions": [
            format!("{NAME} {cmd} --dry-run"),
            format!("{NAME} {cmd} --help"),
        ],
    })
}

fn describes(op: &Value, word: &str) -> bool {
    string(&op["command"]).contains(word)
        || string(&op["summary"]).to_ascii_lowercase().contains(word)
}

/// Accept `glossary add`, `glossary/add` and `glossary_add` for `glossary-add`.
fn resolve<'a>(ops: &'a [Value], name: &str) -> Option<&'a Value> {
    let plain = name.to_ascii_lowercase().replace([' ', '_', '/', '.'], "-");
    ops.iter().find(|op| op["command"] == plain.as_str())
}

/// Name the commands that share words with an unknown one.
fn unknown_command(ops: &[Value], path: &str) -> CliError {
    let lower = path.to_ascii_lowercase();
    let mut found: Vec<(usize, &str)> = ops
        .iter()
        .map(|op| {
            let score = lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter(|w| w.len() > 2 && describes(op, w.trim_end_matches('s')))
                .count();
            (score, string(&op["command"]))
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    found.sort_by_key(|(score, name)| (std::cmp::Reverse(*score), name.len()));
    let similar: Vec<&str> = found.iter().take(5).map(|(_, name)| *name).collect();
    let error = not_found_err(
        "COMMAND_NOT_FOUND",
        &format!("unknown command '{path}', run '{NAME} schema'"),
    );
    if similar.is_empty() {
        return error;
    }
    error
        .with_hint(&format!(
            "Did you mean {}? Search with '{NAME} schema --search TEXT'.",
            similar.join(", ")
        ))
        .with_details(json!({ "similar": similar }))
}

fn pagination_error() -> CliError {
    invalid("pagination needs a list or --items-path /path/to/list")
}

/// Every `output` command refuses to replace a file, so its preview has to fail too.
fn check_output(command: &str, params: &Value) -> Result<()> {
    let Some(out) = params["output"].as_str() else {
        return Ok(());
    };
    let sidecar = (command.starts_with("export-") || command == "draft-pdf")
        .then(|| format!("{out}.audit.json"));
    for path in [Some(out.to_owned()), sidecar].into_iter().flatten() {
        if Path::new(&path).symlink_metadata().is_ok() {
            return Err(invalid_code(
                "OUTPUT_PATH_EXISTS",
                &format!("'{path}' already exists. Choose a new output path"),
            ));
        }
    }
    Ok(())
}

/// Name the missing file here. The system error alone does not say which one.
fn check_inputs(command: &str, params: &Value) -> Result<()> {
    if command == "capabilities" {
        return Ok(());
    }
    if command != "init" {
        let project = string(&params["project"]);
        if !Path::new(project).join("state.json").is_file() {
            return Err(not_found_err(
                "PROJECT_NOT_FOUND",
                &format!("no DocPress project at '{project}'"),
            )
            .with_hint("Create one with 'docpress init --source FILE', or pass --project."));
        }
    }
    for key in ["source", "plan", "highlights", "review"] {
        if let Some(path) = params[key].as_str() {
            if !Path::new(path).exists() {
                return Err(not_found_err(
                    "INPUT_NOT_FOUND",
                    &format!("--{key} file '{path}' not found"),
                )
                .with_hint(PATH_HINT));
            }
        }
    }
    Ok(())
}

fn execute(cmd: &str, opts: &mut Options) -> Result<Option<Value>> {
    let data = catalog()?;
    let ops = data["commands"]
        .as_array()
        .ok_or_else(|| failure("missing commands"))?;
    let schema = cmd == "schema" || cmd.starts_with("schema ") || opts.describe;
    let path = cmd
        .strip_prefix("schema ")
        .unwrap_or(if cmd == "schema" { "" } else { cmd });
    if opts.version || path == "version" {
        check_unknown_flags(opts)?;
        return Ok(Some(json!({
            "name": NAME,
            "version": super::VERSION,
            "schema_version": "1",
            "standard": "agent-first-cli-2026",
            "generator_version": data["generator_version"],
        })));
    }
    let named = resolve(ops, path);
    let path = named.map_or(path, |op| string(&op["command"]));
    if path.is_empty() || opts.help {
        if !opts.help {
            check_unknown_flags(opts)?;
        }
        let query = opts.search.as_deref().map(str::to_ascii_lowercase);
        let list: Vec<_> = ops
            .iter()
            .filter(|op| {
                (path.is_empty() || string(&op["command"]) == path)
                    && query
                        .as_ref()
                        .is_none_or(|q| q.split_whitespace().all(|word| describes(op, word)))
            })
            .collect();
        if list.is_empty() && query.is_none() {
            return Err(unknown_command(ops, path));
        }
        if schema && path.is_empty() {
            let items: Vec<_> = list
                .iter()
                .map(|op| {
                    json!({
                        "command": op["command"],
                        "summary": op["summary"],
                        "destructive": op["destructive"],
                    })
                })
                .collect();
            return Ok(Some(json!(items)));
        }
        println!(
            "{NAME} <command> [options]\n  schema [command]    Inspect commands and typed flags\n  version             Show version\n  setup | manifest    Optional legacy manifest"
        );
        for op in list {
            println!("  {:20} {}", string(&op["command"]), string(&op["summary"]));
            if path == string(&op["command"]) {
                if let Some(flags) = op["flags"].as_object() {
                    for (f, key) in flags {
                        let k = string(key);
                        let required = op["input_schema"]["required"]
                            .as_array()
                            .is_some_and(|r| r.contains(key));
                        println!(
                            "    --{f} <{}> {}",
                            text(&op["input_schema"]["properties"][k]["type"]),
                            if required { "required" } else { "" }
                        );
                    }
                }
            }
        }
        println!(
            "Options: --json --describe --params JSON|@FILE --stdin --dry-run --yes --fields a,b --format json|ndjson --page-size N --limit N --offset N --search TEXT --items-path /ptr --result-file PATH --max-bytes N --full --verbose --quiet\nExit codes: 0=ok 1=error 2=usage 3=validation 4=auth 5=transient 6=not-found"
        );
        return Ok(None);
    }
    let op = named.ok_or_else(|| unknown_command(ops, path))?;
    if schema {
        check_unknown_flags(opts)?;
        return Ok(Some(descriptor(op)));
    }
    // Only the command list searches. Ignoring it here would return unfiltered data.
    if opts.search.is_some() {
        return Err(
            usage("UNKNOWN_OPTION", "unknown option --search").with_hint(&format!(
                "--search filters '{NAME} schema'. To filter the glossary use --query."
            )),
        );
    }
    let params = input(op, opts)?;
    if op["destructive"] == true && !opts.dry && !opts.yes {
        return Err(invalid_code(
            "CONFIRMATION_REQUIRED",
            "destructive command requires --yes",
        ));
    }
    check_output(path, &params)?;
    if opts.dry {
        return Ok(Some(json!({
            "dry_run": true,
            "command": path,
            "backend": data["backend"],
            "params": params,
            "requires_confirmation": op["destructive"] == true,
            "planned_actions": [{"op": data["backend"], "command": path}],
        })));
    }
    let may_write = !is_read_only(op);
    if may_write {
        // Every write answers with one object: refuse before doing it, not after.
        if (opts.page.is_some() || opts.offset != 0) && opts.items_path.is_none() {
            return Err(pagination_error());
        }
        if !opts.full && opts.bytes.is_some_and(|b| b < 64) {
            return Err(budget_error(64));
        }
    }
    check_inputs(path, &params)?;
    if opts.verbose && !opts.quiet {
        eprintln!("[{NAME}] executing '{path}'");
    }
    let manifest: Value =
        serde_json::from_str(super::MANIFEST).map_err(|_| failure("invalid embedded manifest"))?;
    let mut argv = vec![NAME.to_owned(), path.to_owned()];
    for (key, v) in params.as_object().unwrap() {
        argv.push(format!("--{}={}", key.replace('_', "-"), text(v)));
    }
    let matches = super::command(&manifest)
        .try_get_matches_from(argv)
        .map_err(|_| invalid("invalid arguments. Run docpress schema COMMAND"))?;
    let sub = matches
        .subcommand_matches(path)
        .ok_or_else(|| not_found_err("COMMAND_NOT_FOUND", "command not found"))?;
    let mut result = super::run(path, sub, &manifest).map_err(|e| {
        let msg = e.to_string();
        let tag = e.status_tag();
        let error = match e {
            DocPressError::Input(_) | DocPressError::Json(_) => invalid_code("INVALID_INPUT", &msg),
            DocPressError::Validation(_) => invalid_code("VALIDATION_ERROR", &msg),
            DocPressError::Io(e) if e.kind() == std::io::ErrorKind::NotFound => {
                not_found_err("NOT_FOUND", &msg).with_hint(PATH_HINT)
            }
            _ => failure(&msg),
        };
        error.with_details(json!({"status": tag}))
    })?;
    if may_write {
        let mut receipt = json!({
            "backend_succeeded": true, "retryable": false,
            "command": path, "project": params["project"],
        });
        if let Some(output) = params.get("output") {
            receipt["output"] = output.clone();
        }
        opts.completion = Some(receipt);
    }
    if let Some(verify) = op["verify_output"].as_object() {
        let file = string(&params[string(&verify["param"])]);
        let bytes = check_file(file, string(&verify["expected_magic"]))?;
        if env::args_os()
            .next()
            .as_deref()
            .and_then(|arg| Path::new(arg).file_stem())
            .is_some_and(|n| n.eq_ignore_ascii_case("docpress-cli"))
        {
            result = json!({"path":file,"bytes":bytes,"result":result});
        } else if let Some(obj) = result.as_object_mut() {
            obj.insert("bytes".into(), json!(bytes));
            obj.insert("path".into(), json!(file));
        }
    }
    Ok(Some(result))
}

fn project_value(v: &mut Value, fields: &str) -> Result<()> {
    let wanted: Vec<&str> = fields
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if wanted.is_empty() {
        return Err(invalid("empty --fields list"));
    }
    let items: Vec<&mut Value> = match v {
        Value::Array(a) => a.iter_mut().collect(),
        one => vec![one],
    };
    if items.iter().any(|item| !item.is_object()) {
        return Err(invalid("field selection needs an object"));
    }
    // Items may differ: a field only has to exist in one of them.
    if let Some(unknown) = wanted
        .iter()
        .find(|f| !items.is_empty() && !items.iter().any(|item| item.get(**f).is_some()))
    {
        return Err(invalid(&format!("unknown field '{unknown}'")));
    }
    for item in items {
        if let Some(obj) = item.as_object_mut() {
            obj.retain(|k, _| wanted.iter().any(|f| *f == k));
        }
    }
    Ok(())
}

fn continuation_fields(v: &Value) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    if let Some(obj) = v.as_object() {
        for key in ["cursor", "next_cursor", "next_page_token", "next_offset"] {
            if let Some(val) = obj.get(key) {
                if !val.is_null() {
                    out.insert(key.to_owned(), val.clone());
                }
            }
        }
    }
    out
}

/// A completed write keeps its receipt when the answer does not fit, so nobody repeats it.
fn short_receipt(receipt: &Value, limit: usize) -> String {
    let mut short = json!({"backend_succeeded": true, "retryable": false, "truncated": true});
    for key in ["output", "project", "command"] {
        let mut longer = short.clone();
        longer[key] = receipt[key].clone();
        if !receipt[key].is_null() && longer.to_string().len() < limit {
            short = longer;
        }
    }
    short.to_string()
}

fn bound_output(
    rendered: String,
    items: Option<&[Value]>,
    ndjson: bool,
    limit: usize,
    offset: usize,
    cont: &BTreeMap<String, Value>,
) -> Result<String> {
    if rendered.len() < limit {
        return Ok(rendered);
    }
    if limit < 19 {
        return Err(budget_error(19));
    }
    let mut meta = json!({
        "truncated": true,
        "size_hint": {"max_bytes": limit, "full_bytes": rendered.len() + 1},
        "recovery_hint": "Narrow --fields, reduce --page-size, or raise --max-bytes."
    });
    for (k, v) in cont {
        meta[k] = v.clone();
    }
    if let Some(list) = items {
        let mut best = None;
        let (mut lo, mut hi) = (0usize, list.len());
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            let mut info = meta.clone();
            info["total"] = json!(list.len());
            info["shown_items"] = json!(mid);
            if mid < list.len() {
                info["next_offset"] = json!(offset + mid);
            }
            let candidate = if ndjson {
                let mut lines: Vec<String> = list[..mid].iter().map(Value::to_string).collect();
                lines.push(info.to_string());
                lines.join("\n")
            } else {
                info["items"] = json!(&list[..mid]);
                info.to_string()
            };
            if candidate.len() < limit {
                best = Some(candidate);
                lo = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                hi = mid - 1;
            }
        }
        if let Some(text) = best {
            return Ok(text);
        }
    }
    let mut compact = json!({
        "truncated": true,
        "size_hint": {"max_bytes": limit},
        "recovery_hint": "Raise limit"
    });
    for (k, v) in cont {
        compact[k] = v.clone();
    }
    for key in ["recovery_hint", "size_hint"] {
        let s = compact.to_string();
        if s.len() < limit {
            return Ok(s);
        }
        compact.as_object_mut().unwrap().remove(key);
    }
    let s = compact.to_string();
    if s.len() < limit {
        return Ok(s);
    }
    let minimal = json!({"truncated": true}).to_string();
    if minimal.len() < limit {
        Ok(minimal)
    } else {
        Err(budget_error(19))
    }
}

fn output(mut v: Value, opts: &Options) -> Result<String> {
    let limit_bytes = opts.bytes.filter(|_| !opts.full);
    if let Some(max) = limit_bytes {
        if max < 19 {
            return Err(budget_error(19));
        }
    }
    let mut envelope = None;
    if let Some(ptr) = &opts.items_path {
        let target = v
            .pointer_mut(ptr)
            .ok_or_else(|| invalid(&format!("--items-path '{ptr}' not found")))?;
        if !target.is_array() {
            return Err(invalid(&format!("--items-path '{ptr}' is not an array")));
        }
        let items = target.take();
        envelope = Some((ptr, std::mem::replace(&mut v, items)));
    }
    if let Some(a) = v.as_array_mut() {
        *a = std::mem::take(a)
            .into_iter()
            .skip(opts.offset)
            .take(opts.page.unwrap_or(usize::MAX))
            .collect();
    } else if opts.page.is_some() || opts.offset != 0 {
        return Err(pagination_error());
    }
    if let Some(fields) = &opts.fields {
        project_value(&mut v, fields)?;
    }
    if let Some((ptr, mut outer)) = envelope {
        if let Some(slot) = outer.pointer_mut(ptr) {
            *slot = v;
        }
        v = outer;
    }
    let cont = continuation_fields(&v);
    let items = match &opts.items_path {
        Some(ptr) => v.pointer(ptr),
        None => Some(&v),
    }
    .and_then(Value::as_array)
    .map(Vec::as_slice);
    let ndjson = opts.format == OutputFormat::Ndjson;
    let rendered = match items.filter(|_| ndjson) {
        Some([]) => json!({"items": [], "total": 0}).to_string(),
        Some(list) => list
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
        None => v.to_string(),
    };
    let Some(max) = limit_bytes else {
        return Ok(rendered);
    };
    match &opts.completion {
        Some(receipt) if rendered.len() >= max => Ok(short_receipt(receipt, max)),
        _ => bound_output(rendered, items, ndjson, max, opts.offset, &cont),
    }
}

fn start() -> Result<()> {
    use std::io::Write;
    let (cmd, mut opts) = parse(env::args().skip(1).collect())?;
    if !opts.full && opts.bytes.is_some_and(|b| b < 19) {
        return Err(budget_error(19));
    }
    if opts
        .fields
        .as_deref()
        .is_some_and(|s| s.split(',').all(|part| part.trim().is_empty()))
    {
        return Err(invalid_code(
            "INVALID_FIELD_MASK",
            "empty --fields selector",
        ));
    }
    if opts
        .items_path
        .as_deref()
        .is_some_and(|p| !p.starts_with('/'))
    {
        return Err(invalid("expected a JSON pointer starting with /"));
    }
    let mut file = None;
    if !opts.dry && (!cmd.is_empty() || opts.version) && !opts.help {
        if let Some(path) = &opts.result_file {
            if !opts.full && opts.bytes.is_some_and(|b| b < 64) {
                return Err(budget_error(64));
            }
            let mut open = std::fs::OpenOptions::new();
            open.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                open.mode(0o600);
            }
            file = Some(open.open(path).map_err(|_| {
                invalid_code("OUTPUT_PATH_EXISTS", "choose a new writable result path")
            })?);
        }
    }
    let result: Result<()> = (|| {
        if let Some(v) = execute(&cmd, &mut opts)? {
            let rendered = if let Some(f) = file.as_mut() {
                let limit = opts.bytes.take().filter(|_| !opts.full);
                let data = output(v, &opts)?;
                writeln!(f, "{data}")
                    .and_then(|_| f.sync_all())
                    .map_err(|_| failure("cannot save result"))?;
                file.take();
                let mut summary =
                    json!({"saved": true, "path": opts.result_file, "bytes": data.len() + 1});
                if limit.is_some_and(|n| summary.to_string().len() >= n) {
                    summary.as_object_mut().unwrap().remove("path");
                }
                summary.to_string()
            } else {
                output(v, &opts)?
            };
            writeln!(std::io::stdout().lock(), "{rendered}")
                .map_err(|_| failure("stdout write failed"))?;
        }
        Ok(())
    })();
    if result.is_err() && file.is_some() {
        drop(file);
        let _ = std::fs::remove_file(opts.result_file.unwrap());
    }
    result.map_err(|error| {
        let Some(mut receipt) = opts.completion else {
            return error;
        };
        receipt["cause"] = json!(error.code);
        let mut report = CliError::new(
            1,
            "OUTPUT_AFTER_SUCCESS",
            "operational",
            "DocPress completed the operation but could not process its output.",
        )
        .with_hint("Do not repeat the operation. Check the project with docpress info or inspect the output file.")
        .with_details(receipt);
        report.next_actions.clear();
        report
    })
}

pub(super) fn main() {
    if let Err(e) = start() {
        let mut err = json!({
            "type": format!("urn:{NAME}:error:{}", e.category),
            "code": e.code,
            "category": e.category,
            "message": e.message,
            "retryable": e.exit == 5,
            "retry_after_ms": if e.exit == 5 { Value::from(1000) } else { Value::Null },
            "recovery_hint": e.hint,
            "next_actions": e.next_actions,
        });
        if let Some(details) = e.details {
            err["details"] = details;
        }
        eprintln!("{}", json!({ "ok": false, "error": err }));
        std::process::exit(e.exit);
    }
}

fn check_file(path: &str, kind: &str) -> Result<u64> {
    let file = std::fs::File::open(path).map_err(|_| failure("missing output file"))?;
    let size = file
        .metadata()
        .map_err(|_| failure("missing output metadata"))?
        .len();
    let mut head = vec![];
    file.take(512)
        .read_to_end(&mut head)
        .map_err(|_| failure("unreadable output"))?;
    let valid = match kind {
        "png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "pdf" => head.starts_with(b"%PDF-"),
        "zip" => head.starts_with(b"PK\x03\x04"),
        "jpeg" | "jpg" => head.starts_with(b"\xff\xd8\xff"),
        "gif" => head.starts_with(b"GIF8"),
        "svg" => String::from_utf8_lossy(&head).contains("<svg"),
        "webp" => head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"),
        "blend" => head.starts_with(b"BLENDER"),
        _ => false,
    };
    if !valid {
        return Err(failure("unexpected output format"));
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_valid_contract() {
        let data = catalog().unwrap();
        assert_eq!(data["generator_version"], "0.6.0");
        let ops = data["commands"].as_array().unwrap();
        let manifest: Value = serde_json::from_str(crate::MANIFEST).unwrap();
        assert_eq!(manifest["commands"].as_object().unwrap().len(), ops.len());
        for op in ops {
            // Both contracts declare the same effect.
            let declared = &manifest["commands"][string(&op["command"])];
            assert_eq!(declared["read_only"] == true, is_read_only(op), "{op}");
            assert_eq!(op["destructive"], false);
            assert_ne!(declared["destructive"], true);
            let cmd = string(&op["command"]);
            let desc = execute(&format!("schema {cmd}"), &mut Options::default())
                .unwrap()
                .unwrap();
            assert_eq!(desc["command"], cmd);
            assert!(desc["annotations"].is_object());
            assert!(desc["exit_codes"].is_object());
            assert!(desc["output_schema"].is_object());
            assert!(desc["input_examples"]
                .as_array()
                .is_some_and(|examples| !examples.is_empty()));
            let mut opts = Options::default();
            opts.flags.insert("unknown!flag".into(), Some("x".into()));
            assert!(input(op, &opts).is_err());
        }
    }

    fn line(words: &[&str]) -> Result<Option<Value>> {
        let (cmd, mut opts) = parse(words.iter().map(|w| (*w).to_owned()).collect())?;
        execute(&cmd, &mut opts)
    }

    #[test]
    fn previews_keep_the_exact_text() {
        let plan = line(&[
            "delete",
            "--block",
            "b1",
            "--reason",
            "x",
            "--dry-run",
            "--match",
            "API_KEY=abc https://user:pass@host/",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            plan["params"]["match"],
            "API_KEY=abc https://user:pass@host/"
        );
    }

    #[test]
    fn an_option_without_value_never_hides_the_next_one() {
        let plan = line(&["init", "--source", "a.md", "--ocr", "--dry-run"])
            .unwrap()
            .unwrap();
        assert_eq!(plan["params"]["ocr"], true);
        let err = line(&["init", "--source", "--dry-run"]).unwrap_err();
        assert_eq!((err.exit, err.code.as_str()), (2, "MISSING_VALUE"));
        assert!(line(&["init", "--fields", "--dry-run"]).is_err());
    }

    #[test]
    fn spaced_names_resolve_and_unknown_ones_suggest() {
        for words in [
            &["schema", "export", "pdf"][..],
            &["export_pdf", "--describe"],
        ] {
            assert_eq!(line(words).unwrap().unwrap()["command"], "export-pdf");
        }
        let err = line(&["glossary", "delete"]).unwrap_err();
        assert_eq!(err.exit, 6);
        assert!(err.details.unwrap()["similar"]
            .as_array()
            .unwrap()
            .contains(&json!("glossary-remove")));
        assert_eq!(line(&["glossary", "--search", "x"]).unwrap_err().exit, 2);
        let found = line(&["schema", "--search", "pdf export"])
            .unwrap()
            .unwrap();
        assert!(found
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["command"] == "export-pdf"));
    }

    #[test]
    fn a_completed_write_keeps_its_receipt_when_truncated() {
        let receipt = json!({"backend_succeeded": true, "retryable": false,
            "command": "export-pdf", "project": "study.docpress", "output": "a.pdf"});
        for limit in [64usize, 100, 200] {
            let opts = Options {
                bytes: Some(limit),
                completion: Some(receipt.clone()),
                ..Default::default()
            };
            let text = output(json!({"long": "x".repeat(400)}), &opts).unwrap();
            assert!(text.len() < limit, "{text}");
            let short: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(short["backend_succeeded"], true);
            assert_eq!(short["retryable"], false);
            assert_eq!(short["truncated"], true);
            assert_eq!(limit >= 100, short["output"] == "a.pdf");
        }
    }

    #[test]
    fn lists_with_different_items_and_objects() {
        let fields = |v: Value, f: &str| {
            output(
                v,
                &Options {
                    fields: Some(f.into()),
                    ..Default::default()
                },
            )
        };
        let mixed = json!([{"a": 1}, {"a": 2, "b": 3}]);
        assert_eq!(fields(mixed, "a, b").unwrap(), r#"[{"a":1},{"a":2,"b":3}]"#);
        assert!(fields(json!([{"a": 1}]), "z").is_err());
        let nd = Options {
            format: OutputFormat::Ndjson,
            ..Default::default()
        };
        assert_eq!(output(json!([]), &nd).unwrap(), r#"{"items":[],"total":0}"#);
        let page = Options {
            page: Some(1),
            ..Default::default()
        };
        assert!(output(json!({"a": []}), &page).is_err());
    }

    #[test]
    fn strict_max_bytes_json_and_ndjson_include_metadata_and_newline() {
        let data = json!([
            {"command": "init", "summary": "Extract a source file"},
            {"command": "info", "summary": "Show project status"},
            {"command": "diff", "summary": "Compare source and edits"}
        ]);
        for fmt in [OutputFormat::Json, OutputFormat::Ndjson] {
            for budget in [19usize, 80, 140, 512] {
                let s = output(
                    data.clone(),
                    &Options {
                        format: fmt,
                        bytes: Some(budget),
                        ..Default::default()
                    },
                )
                .unwrap();
                assert!(s.len() < budget, "budget={budget} len={}", s.len());
                for line in s.lines() {
                    serde_json::from_str::<Value>(line).unwrap();
                }
            }
        }
        let err = output(
            data,
            &Options {
                bytes: Some(10),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(err.exit, 3);
        assert_eq!(err.code, "OUTPUT_BUDGET_TOO_SMALL");
    }

    #[test]
    fn items_path_and_cursor_preservation() {
        let data = json!({
            "blocks": [{"id": "b1"}, {"id": "b2"}, {"id": "b3"}],
            "cursor": "next-page"
        });
        let sliced: Value = serde_json::from_str(
            &output(
                data.clone(),
                &Options {
                    items_path: Some("/blocks".into()),
                    page: Some(2),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(sliced["blocks"].as_array().unwrap().len(), 2);
        let bounded: Value = serde_json::from_str(
            &output(
                data,
                &Options {
                    bytes: Some(60),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(bounded["truncated"], true);
        assert_eq!(bounded["cursor"], "next-page");
    }

    #[test]
    fn unknown_flags_and_missing_command_fail_loud() {
        let (cmd, mut opts) = parse(vec!["--unknown=1".into()]).unwrap();
        let err = execute(&cmd, &mut opts).unwrap_err();
        assert_eq!(err.exit, 2);
        assert_eq!(err.code, "UNKNOWN_OPTION");

        let (cmd, mut opts) = parse(vec!["schema".into(), "nonexistent-probe-999".into()]).unwrap();
        let err = execute(&cmd, &mut opts).unwrap_err();
        assert_eq!(err.exit, 6);
        assert_eq!(err.code, "COMMAND_NOT_FOUND");
    }

    #[test]
    fn version_and_schema_search() {
        let (cmd, mut opts) = parse(vec!["--version".into()]).unwrap();
        let v = execute(&cmd, &mut opts).unwrap().unwrap();
        assert_eq!(v["version"], crate::VERSION);
        assert_eq!(v["generator_version"], "0.6.0");
        assert_eq!(v["standard"], "agent-first-cli-2026");

        let (cmd, mut opts) = parse(vec![
            "schema".into(),
            "--search".into(),
            "zzzz_no_match_99999".into(),
        ])
        .unwrap();
        let empty = execute(&cmd, &mut opts).unwrap().unwrap();
        assert_eq!(empty, json!([]));

        let (_, opts) = parse(vec![
            "schema".into(),
            "--format".into(),
            "ndjson".into(),
            "--json".into(),
            "--verbose".into(),
            "--quiet".into(),
        ])
        .unwrap();
        assert!(opts.format == OutputFormat::Json);
        assert!(opts.verbose && opts.quiet);
    }
}
