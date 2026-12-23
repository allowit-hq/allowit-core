//! Rust and Python must reject the same nonportable source and derive the same prefix.
use allowit_core::policy_source::{source_shape, source_shape_with_host_calls};
use serde_json::Value;

const CANONICAL: &str = include_str!("fixtures/portable-policy.rs");
const TREASURY: &str = include_str!("fixtures/treasury-policy.rs");

/// The treasury policy compiles on the host against this package as `allowit`.
#[allow(dead_code)]
mod treasury {
    use allowit_core as allowit;
    include!("fixtures/treasury-policy.rs");
}

/// The source gate admits typed `.ok()` reads, and the same source evaluates on the host.
#[test]
fn treasury_policy_with_typed_reads_passes_the_gate_and_evaluates() {
    let shape = source_shape(TREASURY).unwrap();
    assert!(!shape.canonical_only && !shape.writes_state);
    let _: fn(&allowit_core::AllowitContext) -> allowit_core::Result = treasury::execute;
}

fn vectors(text: &str) -> Vec<Value> {
    serde_json::from_str(text).expect("vector file is JSON")
}

#[test]
fn source_gate_matches_policy_source_py() {
    let vectors = vectors(include_str!("fixtures/policy-source-vectors.json"));
    assert!(vectors.len() > 300);
    let mut accepted = 0;
    for v in &vectors {
        let head = v["head"].as_u64().unwrap() as usize;
        let tail = v["tail"].as_u64().unwrap() as usize;
        let source = format!(
            "{}{}{}",
            &CANONICAL[..head],
            v["middle"].as_str().unwrap(),
            &CANONICAL[CANONICAL.len() - tail..]
        );
        let shape = source_shape(&source);
        if v["accepted"].as_bool().unwrap() {
            accepted += 1;
            let shape =
                shape.unwrap_or_else(|e| panic!("Python accepts, Rust rejects: {e}\n{source}"));
            let prefix: Vec<String> = serde_json::from_value(v["prefix"].clone()).unwrap();
            assert_eq!(shape.prefix, prefix, "{source}");
            assert_eq!(
                shape.writes_state,
                v["writes_state"].as_bool().unwrap(),
                "{source}"
            );
        } else {
            assert!(
                shape.is_err(),
                "Python rejects ({}), Rust accepts:\n{source}",
                v["error"]
            );
        }
    }
    assert!(accepted > 100 && accepted < vectors.len());
}

#[test]
fn only_exact_registered_host_calls_extend_the_server_source_gate() {
    for vector in vectors(include_str!("fixtures/host-call-vectors.json")) {
        let body = vector["body"].as_str().unwrap();
        let source = format!(
            "use allowit::prelude::*; pub fn execute(ctx: &AllowitContext) -> allowit::Result {{
                allowit::payment_limit(ctx, &ctx.params[allowit::PAYMENT_LIMIT])?;
                {body}
                Ok(())
            }}"
        );
        let registered = vector["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| (pair[0].as_str().unwrap(), pair[1].as_str().unwrap()))
            .collect::<Vec<_>>();
        let checked = source_shape_with_host_calls(&source, &registered);
        if vector["accepted"].as_bool().unwrap() {
            let checked = checked.unwrap_or_else(|error| panic!("{body}: {error}"));
            assert_eq!(checked.prefix, ["payment_limit"]);
            assert!(!checked.canonical_only);
            assert!(!checked.writes_state);
        } else {
            assert!(checked.is_err(), "{body}");
        }
        if body.starts_with("vendor::") {
            assert!(source_shape(&source).is_err(), "{body}");
        }
    }
    assert!(source_shape_with_host_calls(CANONICAL, &[("vendor", "quote"); 129]).is_err());
    let oversized = format!("// {}\n{CANONICAL}", "é".repeat(8000));
    assert!(source_shape(&oversized).is_ok());
    assert!(source_shape_with_host_calls(&oversized, &[("vendor", "quote")]).is_err());
}

/// `as_str()` reads the text of a portable `String` in server mode only, with no argument. A
/// contract string has no such method, so the portable profile rejects it.
#[test]
fn server_mode_alone_admits_the_text_of_a_portable_string() {
    let source = |body: &str| {
        format!(
            "use allowit::prelude::*; pub fn execute(ctx: &AllowitContext) -> allowit::Result {{
                allowit::payment_limit(ctx, &ctx.params[allowit::PAYMENT_LIMIT])?;
                let query: String = allowit::param(ctx, \"web_query\");
                {body}
                Ok(())
            }}"
        )
    };
    const SEARCH: &[(&str, &str)] = &[("allowit", "internet_search")];
    let passed = source(
        "allowit::internet_search(ctx, &allowit::AllowitInternetSearch { query: query.as_str() })?;",
    );
    assert!(source_shape_with_host_calls(&passed, SEARCH).is_ok());
    // The portable profile, also for source that names no server function.
    let error = source_shape(&source("let _ = query.as_str();")).unwrap_err();
    assert!(error.to_string().contains("the method `as_str`"), "{error}");
    // Server mode admits the bare call only.
    for body in [
        "let _ = query.as_str(0);",
        "let _ = query.as_bytes();",
        "let _ = query.to_string();",
    ] {
        assert!(
            source_shape_with_host_calls(&source(body), SEARCH).is_err(),
            "{body}"
        );
    }
}

#[test]
fn packaged_resources_compile_and_reject_against_their_own_portable_library() {
    use allowit_core::policy_source::{
        PORTABLE_CORE_RS, PORTABLE_LIB_RS, PORTABLE_TERMS, PYTHON_HELPER, PYTHON_HELPER_TERMS,
    };
    use std::{fs, process::Command, time::SystemTime};

    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("allowit-resource-{}-{nonce}", std::process::id()));
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    builder.create(&directory).unwrap();
    struct RemoveDirectory(std::path::PathBuf);
    impl Drop for RemoveDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = RemoveDirectory(directory.clone());
    // The text that a host ships beside the portable sources is the bytes of their licence file.
    // The helper's copy is checked against `scripts/LICENSE` by `generate-presentation.mjs --check`.
    assert_eq!(PORTABLE_TERMS, include_str!("../src/portable/LICENSE"));
    for subdirectory in ["scripts", "crates/allowit-core/src/portable"] {
        fs::create_dir_all(directory.join(subdirectory)).unwrap();
    }
    for (path, bytes) in [
        ("scripts/policy_source.py", PYTHON_HELPER),
        ("scripts/LICENSE", PYTHON_HELPER_TERMS),
        ("crates/allowit-core/src/portable/lib.rs", PORTABLE_LIB_RS),
        ("crates/allowit-core/src/portable/core.rs", PORTABLE_CORE_RS),
        ("crates/allowit-core/src/portable/LICENSE", PORTABLE_TERMS),
        ("policy.rs", CANONICAL),
    ] {
        fs::write(directory.join(path), bytes).unwrap();
    }
    fs::write(
        directory.join("invalid.rs"),
        CANONICAL.replace("ctx: &AllowitContext", "ctx: &mut AllowitContext"),
    )
    .unwrap();
    let output = Command::new("python3")
        .arg("-c")
        .arg(
            r#"import sys
from pathlib import Path
root = Path(sys.argv[1])
sys.path.insert(0, str(root / 'scripts'))
import policy_source
policy_source.standard_prefix((root / 'policy.rs').read_text())
policy_source.host_compile(root / 'policy.rs')
try:
    policy_source.host_compile(root / 'invalid.rs')
except ValueError:
    pass
else:
    raise AssertionError('invalid source compiled')
"#,
        )
        .arg(&directory)
        .output()
        .expect("the packaged source check requires python3 and rustc");
    assert!(
        output.status.success(),
        "packaged helper failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
