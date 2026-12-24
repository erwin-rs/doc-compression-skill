#![forbid(unsafe_code)]
//! Adapted from Cli-craft 0.5.0 (Apache-2.0). Dispatch into the linked Rust
//! engine, without spawning another executable or requiring a local manifest.
use docpress_core::model::DocPressError;
use serde_json::{json, Value};
use std::path::Path;
use std::{collections::BTreeMap, env, io::Read};

const NAME: &str = "docpress";
const GENERATOR_VERSION: &str = "0.5.0";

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
fn redact(v: &mut Value) {
    match v {
        Value::Object(obj) => {
            for (k, x) in obj {
                let key = k.to_ascii_lowercase();
                if [
                    "secret",
                    "token",
                    "password",
                    "authorization",
                    "api_key",
                    "api-key",
                    "apikey",
                    "credential",
                    "cookie",
                ]
                .iter()
                .any(|s| key.contains(s))
                    || key == "key"
                {
                    *x = json!("[REDACTED]");
                } else {
                    redact(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(redact),
        _ => {}
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    #[default]
    Json,
    Ndjson,
}

#[derive(Default)]
struct Options {
    flags: BTreeMap<String, String>,
    rest: Vec<String>,
    dry: bool,
    yes: bool,
    help: bool,
    describe: bool,
    verbose: bool,
    quiet: bool,
    fields: Option<String>,
    bytes: Option<usize>,
    full: bool,
    page: Option<usize>,
    limit: Option<usize>,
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
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(String::from)
                .or_else(|| iter.next().filter(|v| !v.starts_with("--")))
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
            "--version" | "-V" => cmd.push("version".into()),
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
            "--page-size" => {
                opts.page = Some(value()?.parse().map_err(|_| invalid("invalid page size"))?)
            }
            "--limit" => opts.limit = Some(value()?.parse().map_err(|_| invalid("invalid limit"))?),
            "--offset" => opts.offset = value()?.parse().map_err(|_| invalid("invalid offset"))?,
            "--params" => opts.params = Some(value()?),
            "--stdin" => opts.stdin = true,
            _ if key.starts_with("--") => {
                if opts
                    .flags
                    .insert(key[2..].replace('_', "-"), value()?)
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

fn input(op: &Value, opts: &Options) -> Result<Value> {
    if op["passthrough"] != true && !opts.rest.is_empty() {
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
        serde_json::from_str(s).map_err(|_| invalid("expected JSON parameters"))?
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
        params[key] =
            if ty == "string" || ty.as_array().is_some_and(|a| a.contains(&json!("string"))) {
                json!(raw)
            } else if ty.is_null() {
                serde_json::from_str(raw).unwrap_or_else(|_| json!(raw))
            } else {
                serde_json::from_str(raw).map_err(|_| invalid(&format!("--{flag} expects {ty}")))?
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
            return Err(invalid(
                "invalid parameter or value. Check docpress schema COMMAND",
            ));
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
    op["destructive"] != true
        && matches!(
            string(&op["command"]),
            "capabilities"
                | "info"
                | "pages"
                | "next"
                | "page"
                | "block"
                | "diff"
                | "glossary"
                | "history"
        )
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
        "output_schema": {"type": "object"},
        "flags": op["flags"],
        "destructive": destructive,
        "passthrough": op["passthrough"] == true,
        "annotations": {
            "read_only": read_only,
            "destructive": destructive,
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

fn execute(cmd: &str, opts: &mut Options) -> Result<Option<Value>> {
    let data = catalog()?;
    let ops = data["commands"]
        .as_array()
        .ok_or_else(|| failure("missing commands"))?;
    let schema = cmd == "schema" || cmd.starts_with("schema ") || opts.describe;
    let path = cmd
        .strip_prefix("schema ")
        .unwrap_or(if cmd == "schema" { "" } else { cmd });
    if path == "version" {
        check_unknown_flags(opts)?;
        return Ok(Some(json!({
            "name": NAME,
            "version": super::VERSION,
            "schema_version": "1",
            "standard": "agent-first-cli-2026",
            "generator_version": GENERATOR_VERSION,
        })));
    }
    if path.is_empty() || opts.help {
        check_unknown_flags(opts)?;
        let query = opts.search.as_deref().map(str::to_ascii_lowercase);
        let list: Vec<_> = ops
            .iter()
            .filter(|op| {
                let name = string(&op["command"]);
                let prefix_ok =
                    path.is_empty() || name == path || name.starts_with(&format!("{path} "));
                let search_ok = query.as_ref().is_none_or(|q| {
                    name.to_ascii_lowercase().contains(q)
                        || string(&op["summary"]).to_ascii_lowercase().contains(q)
                });
                prefix_ok && search_ok
            })
            .collect();
        if list.is_empty() && query.is_none() {
            return Err(not_found_err(
                "COMMAND_NOT_FOUND",
                &format!("unknown command '{path}'"),
            ));
        }
        if schema && path.is_empty() {
            if opts.page.is_none() {
                opts.page = opts.limit;
            }
            let items: Vec<_> = list
                .iter()
                .map(|op| {
                    json!({
                        "command": op["command"],
                        "summary": op["summary"],
                        "destructive": op["destructive"] == true,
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
                if op["passthrough"] == true {
                    println!("    -- <backend arguments>");
                }
            }
        }
        println!(
            "Options: --json --describe --params JSON --stdin --dry-run --yes --fields a,b --format json|ndjson --page-size N --limit N --offset N --search TEXT --items-path /ptr --result-file PATH --max-bytes N --full --verbose --quiet"
        );
        return Ok(None);
    }
    let op = ops.iter().find(|o| o["command"] == path).ok_or_else(|| {
        not_found_err(
            "COMMAND_NOT_FOUND",
            &format!("unknown command '{path}', run '{NAME} schema'"),
        )
    })?;
    if schema {
        check_unknown_flags(opts)?;
        return Ok(Some(descriptor(op)));
    }
    let params = input(op, opts)?;
    if op["destructive"] == true && !opts.dry && !opts.yes {
        return Err(invalid_code(
            "CONFIRMATION_REQUIRED",
            "destructive command requires --yes",
        ));
    }
    if opts.dry {
        let mut plan = json!({
            "dry_run": true,
            "command": path,
            "backend": data["backend"],
            "params": params,
            "requires_confirmation": op["destructive"] == true,
            "planned_actions": [{"op": data["backend"], "command": path}],
        });
        redact(&mut plan);
        return Ok(Some(plan));
    }
    let may_write = !is_read_only(op);
    if may_write && !opts.full && opts.bytes.is_some_and(|b| b < 64) {
        return Err(budget_error(64));
    }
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
        match e {
            DocPressError::Input(_) => {
                invalid_code("INVALID_INPUT", &msg).with_details(json!({"status": tag}))
            }
            DocPressError::Validation(_) => {
                invalid_code("VALIDATION_ERROR", &msg).with_details(json!({"status": tag}))
            }
            _ => failure(&msg).with_details(json!({"status": tag})),
        }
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
    let project = |item: &mut Value| -> Result<()> {
        let obj = item
            .as_object_mut()
            .ok_or_else(|| invalid("field selection needs an object"))?;
        if wanted.iter().any(|f| !obj.contains_key(*f)) {
            return Err(invalid("unknown field"));
        }
        obj.retain(|k, _| wanted.iter().any(|f| *f == k));
        Ok(())
    };
    if let Some(a) = v.as_array_mut() {
        for x in a {
            project(x)?;
        }
    } else {
        project(v)?;
    }
    Ok(())
}

fn slice_array(a: &mut Vec<Value>, offset: usize, size: Option<usize>) {
    let take_n = size.unwrap_or(a.len());
    *a = std::mem::take(a)
        .into_iter()
        .skip(offset)
        .take(take_n)
        .collect();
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
    let page_size = opts.page.or(opts.limit);
    if let Some(ptr) = &opts.items_path {
        let target = v
            .pointer_mut(ptr)
            .ok_or_else(|| invalid(&format!("--items-path '{ptr}' not found")))?;
        let arr = target
            .as_array_mut()
            .ok_or_else(|| invalid(&format!("--items-path '{ptr}' is not an array")))?;
        slice_array(arr, opts.offset, page_size);
        if let Some(fields) = &opts.fields {
            project_value(target, fields)?;
        }
    } else {
        if let Some(a) = v.as_array_mut() {
            slice_array(a, opts.offset, page_size);
        }
        if let Some(fields) = &opts.fields {
            project_value(&mut v, fields)?;
        }
    }
    let cont = continuation_fields(&v);
    let items_slice: Option<Vec<Value>> = if let Some(ptr) = &opts.items_path {
        v.pointer(ptr).and_then(Value::as_array).cloned()
    } else {
        v.as_array().cloned()
    };
    let ndjson = opts.format == OutputFormat::Ndjson;
    let rendered = if ndjson {
        if let Some(arr) = items_slice.as_deref() {
            arr.iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            v.to_string()
        }
    } else {
        v.to_string()
    };
    if let Some(max) = limit_bytes {
        return bound_output(
            rendered,
            items_slice.as_deref(),
            ndjson,
            max,
            opts.offset,
            &cont,
        );
    }
    Ok(rendered)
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
    if !opts.dry && !cmd.is_empty() && !opts.help {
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
        assert_eq!(data["generator_version"], GENERATOR_VERSION);
        let ops = data["commands"].as_array().unwrap();
        assert!(!ops.is_empty());
        for op in ops {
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
            opts.flags.insert("unknown!flag".into(), "x".into());
            assert!(input(op, &opts).is_err());
        }
    }

    #[test]
    fn fields_and_secrets() {
        let mut v = json!([{"token":"secret","id":1}]);
        redact(&mut v);
        assert_eq!(v[0]["token"], "[REDACTED]");
        assert_eq!(
            output(
                v,
                &Options {
                    fields: Some(" id ".into()),
                    ..Default::default()
                }
            )
            .unwrap(),
            r#"[{"id":1}]"#
        );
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
        assert_eq!(v["generator_version"], GENERATOR_VERSION);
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
