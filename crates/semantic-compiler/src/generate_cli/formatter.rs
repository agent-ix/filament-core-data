use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::thread;

use agent_ix_semantic_compiler::support;
use ix_trace_rs::implements;

use super::read_bounded;

const STDOUT_LIMIT: usize = 64 * 1024 * 1024;
const STDERR_LIMIT: usize = 64 * 1024;

#[implements("FR-071-AC-15", "FR-071-AC-21")]
pub(super) fn pinned(text: &str, path: &str) -> Result<String, String> {
    if path == agent_ix_semantic_compiler::targets::contracts::DESCRIPTOR {
        return Ok(text.to_owned());
    }
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str());
    if !matches!(extension, Some("ts" | "json")) {
        return Ok(text.to_owned());
    }
    run(text, path).map_err(|error| format!("the pinned Biome formatter failed on {path}: {error}"))
}

fn run(text: &str, path: &str) -> Result<String, String> {
    // The ignore file concerns files on disk. The text arrives on standard input,
    // and a bundle is not a Git checkout.
    let mut child = support::biome()
        .map_err(|error| error.to_string())?
        .args(["format", "--vcs-enabled=false"])
        .arg(format!("--stdin-file-path={path}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("formatter pipes are unavailable".to_owned());
    };
    let bytes = thread::scope(|scope| -> Result<Vec<u8>, String> {
        let stdout = scope.spawn(move || read_bounded(stdout, STDOUT_LIMIT));
        let stderr = scope.spawn(move || read_bounded(stderr, STDERR_LIMIT));
        let written = stdin.write_all(text.as_bytes());
        drop(stdin);
        let status = child.wait().map_err(|error| error.to_string())?;
        let stdout = stdout
            .join()
            .map_err(|_| "formatter stdout reader panicked")??;
        let stderr = stderr
            .join()
            .map_err(|_| "formatter stderr reader panicked")??;
        if !status.success() {
            let detail = String::from_utf8_lossy(&stderr);
            return Err(if detail.trim().is_empty() {
                status.to_string()
            } else {
                detail.trim().to_owned()
            });
        }
        written.map_err(|error| error.to_string())?;
        Ok(stdout)
    })?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;

    use super::pinned;

    #[test]
    #[trace("FR-071-AC-21")]
    fn pinned_formatter_is_idempotent_and_refuses_malformed_source() {
        let types =
            pinned("export type Count=number", "types.ts").expect("pinned TypeScript formatter");
        assert_eq!(types, "export type Count = number;\n");
        assert_eq!(pinned(&types, "types.ts").unwrap(), types);
        let json = pinned("{\"type\":\"module\"}", "package.json").expect("pinned JSON formatter");
        assert_eq!(json, "{\n\t\"type\": \"module\"\n}\n");
        assert_eq!(pinned(&json, "package.json").unwrap(), json);
        assert_eq!(pinned("untouched\n", "LICENSE").unwrap(), "untouched\n");
        let error = pinned("export type Count =", "types.ts").expect_err("invalid source");
        assert!(error.starts_with("the pinned Biome formatter failed on types.ts:"));
    }
}
