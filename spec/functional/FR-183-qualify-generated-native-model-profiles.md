---
id: FR-183
title: "Qualify generated native model profiles"
type: FR
---

# FR-183: Qualify generated native model profiles

## Description

When the qualification generates native declarations, the qualification SHALL
construct, validate and serialize native objects in Rust, TypeScript, Pydantic v2
and Pydantic dataclasses without loading a behavior evaluator.

When the generated module dataclass constructor receives explicit arguments,
the generated validator SHALL reject a null for an optional non-nullable member.
Module declaration IR identifies its source as the module package itself and
uses the spec-bundle dialect, as emitted by FR-155.
When the presence-aware adapter constructs a generated module dataclass without
authored defaults, the adapter SHALL distinguish omitted members from explicit null.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-183-AC-1 | Each generated profile constructs and serializes native objects and refuses invalid structural inputs. Rust's generated model depends only on Serde. A wide integer and high-precision decimal retain their exact wire values. | Test (TC-2514) |
| FR-183-AC-2 | Before exchange, actual dataclass construction preserves omitted and explicit-null implementationLanguage, preserves nested absence, observes nested edits, and refuses an explicit null criticality through positional and keyword constructor calls, the adapter and mapping decode. | Test (TC-2515) |

## Dependencies

FR-155 supplies native module declaration generation.
