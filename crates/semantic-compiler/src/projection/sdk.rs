//! Bridge to the pinned TypeSpec and Apache Arrow JavaScript APIs.
use super::{invalid, Failure, Result};
use ix_trace_rs::implements;
use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[implements("FR-151-AC-10")]
pub(super) fn invoke(root: &Path, action: &str, input: &Value) -> Result<Value> {
    let mut child = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["--input-type=module", "-e", include_str!("sdk.mjs"), action])
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Failure::Unavailable(format!("node {action}: {e}")))?;
    let write = child
        .stdin
        .take()
        .ok_or_else(|| invalid("missing SDK input"))?
        .write_all(&serde_json::to_vec(input)?);
    let reply = child.wait_with_output()?;
    if !reply.status.success() {
        let reason = String::from_utf8_lossy(&reply.stderr).into_owned();
        return Err(match reply.status.code() {
            Some(3) => Failure::Unavailable(reason),
            _ => invalid(reason),
        });
    }
    write?;
    Ok(serde_json::from_slice(&reply.stdout)?)
}
