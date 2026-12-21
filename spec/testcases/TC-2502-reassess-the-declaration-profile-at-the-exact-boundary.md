---
id: TC-2502
title: "Reassess the declaration profile at the exact boundary"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
---
# TC-2502: Reassess the declaration profile at the exact boundary

## Description

Verify the archive and report binding on both production routes under
[FR-171-AC-8](../functional/FR-171-qualify-the-supported-compiler-generation.md).

## Test Procedure

Use both assessment routes with a reviewed initial fixture and its exact
retained archive, receipt, declaration-profile report and native profile
observations. Keep the consumer decisions and publication review pending.
In independent controls, remove the required report, alter its bytes, replace
one tracked member under the retained extraction while preserving the index,
or substitute the profile or a report for a different revision. Keep the
rest of the candidate evidence exact. For the path containment control, use
an otherwise matching report input that resolves outside the permitted root
and instrument the content read. Include a cross-revision report with a
matching file digest so release identity is checked separately.

In a controlled assessment of the earlier `9dbc7377` target, supply the new
candidate's report bytes unchanged. Use the earlier target's exact archive
and receipt. Compare their digests against their preserved values after both
assessments.

## Expected Results

Both routes credit the matching local observation and retain the pending
consumer and publication decisions. Each adverse case holds and names the
affected report, input or release identity. The out-of-root case records no
content read outside the permitted root. The new report earns no profile
credit on the earlier target. The earlier archive, receipt and reports retain
their original identities.
