---
id: NFR-045
title: "Generate the typed exports offline and within bounds"
type: NFR
quality_attribute: security
---
# NFR-045: Generate the typed exports offline and within bounds

## Statement

A third-party generator of a typed export SHALL reach no network, SHALL produce
the same files from the same input, and SHALL be stopped when it exceeds its
time or output limit.

## Scope

- The generators of the Java and C# exports.

## Rationale

The schemas carry `https` identifiers, and a generator handed an unknown
reference tries to fetch it. The model's names and descriptions reach a
third-party program and the source it writes.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|---|---|---|---|
| Connections a generation makes | 0 | 0 | A listening proxy |
| Differing bytes between two generations | 0 | 0 | Comparison |
| Time and output past the limit | Refused | Refused | Test |

## Verification

The runner clears the environment and sends HTTP and HTTPS to a closed local
port. A listening proxy shows that an outside reference reaches only the proxy
and that a whole bundle makes no connection.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| NFR-045-AC-1 | An outside reference is refused before generation; handed straight to the generator it fails with no file; a whole bundle makes no connection. | Test |
| NFR-045-AC-2 | Two generations of one document are byte-identical and their manifest equals the committed one. | Test |
| NFR-045-AC-3 | The generator runs with a cleared environment in a scratch directory. | Inspection |
| NFR-045-AC-4 | A run past its time or output limit is stopped and refused. | Test |
| NFR-045-AC-5 | A refused generation writes no output file. | Test |
