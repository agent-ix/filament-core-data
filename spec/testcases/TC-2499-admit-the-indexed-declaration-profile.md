---
id: TC-2499
title: "Admit the indexed declaration profile"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "verifies"
---
# TC-2499: Admit the indexed declaration profile

## Description

Verify the generic admission and index-specific checks in
[FR-088-AC-18](../functional/FR-088-ship-the-modular-kernel-json-schema.md).

## Test Procedure

Stage the approved companion from its fixed path in the new candidate archive.
Place another schema-valid profile elsewhere in the profiles directory. Use
the canonical profile as the positive control, then remove only that file to
test selection. Test a malformed companion at the fixed path separately.

Use schema-valid copies at the canonical path and independently alter the
identity, the version, or one required profile-level value. Include a wrong
authority and a nonempty list naming an indexed export as an allowed omission.
Exercise the wrong edit direction, round-trip level, unknown policy, enrichment
and materialization lifetime. In separate copies, alter one scoped JSON option
at a time. Confirm generic admission for each schema-valid negative before
scoped validation, with the source and index fixed.

Pad a conforming profile with whitespace up to `maxInputBytes`. Use a second
copy exactly one byte over the same limit. Observe whether the parser is called.

## Expected Results

The approved profile admits from the canonical path despite the other file.
Removing the canonical profile holds without selecting the other file. The
malformed profile holds at admission. Each schema-valid negative holds at its
altered identity, version, policy or option. The exactly-at-limit profile
admits. The extra byte produces the blocking `maxInputBytes` diagnostic before
parsing. Each refusal identifies the affected input and withholds a passing
report.
