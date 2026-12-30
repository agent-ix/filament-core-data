---
id: TC-2500
title: "Bind all indexed declarations to the archived producer"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "verifies"
---
# TC-2500: Bind all indexed declarations to the archived producer

## Description

Verify the complete producer and offline resolution evidence in
[FR-088-AC-19](../functional/FR-088-ship-the-modular-kernel-json-schema.md).

## Test Procedure

From the verified candidate archive, run the pinned FR-033 producer in
comparison mode with the original checkout hidden and network access denied.
Compare every indexed file against the generated files and inventory. Resolve
each `path` relative to the index directory and compare the index bytes with
the committed input. Register and resolve every schema and reference through
the exact local index.

In separate disposable copies, remove the declared `DecimalPolicy.scale`
property and its required entry, or reopen a sealed object. Preserve each
document identity and index entry. In independent controls, remove a wire-union
entry, add an unindexed file, repeat an index entry, or insert a reference whose
target cannot resolve locally. Run the relevant comparison or resolution check.

## Expected Results

The 0.4.5 and 0.4.6 fixtures account for all 37 and 38 files and resolve every reference in
the local set through the existing index-relative paths. The index is
byte-identical to the committed input. The report ties the derived package,
schema identities, dialect and reference facts to the archived producer and
its lock inputs. Each same-identity change fails the byte comparison and names
the changed file. Each inventory or resolution defect names the affected
document. A refusal leaves the committed output intact and supplies no passing
declaration-profile report.
