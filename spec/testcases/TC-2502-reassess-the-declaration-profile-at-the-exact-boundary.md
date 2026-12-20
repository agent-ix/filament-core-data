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
In independent controls, alter the report bytes, replace one tracked member
under the retained extraction while preserving the index, or substitute the
profile or a report for a different revision. Include a cross-revision report
with a matching file digest so release identity is checked separately. Compare
the original `9dbc7377` receipt and archive digests to their preserved values.

## Expected Results

Both routes credit the matching local observation and retain the pending
consumer and publication decisions. Each substitution holds and names the
affected report, input or release identity. Both routes retain the earlier
archive and its reports under the original identity.
