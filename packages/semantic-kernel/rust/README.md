# agent-ix-semantic-kernel

Generated Rust/Serde declarations for the semantic contract `agent-ix/semantic-kernel`.

This crate is generated. Edit the contract, not this crate: the next
generation overwrites every file here, and a hand edit is invisible to the
determinism gate that compares two generations byte for byte.

## Declared gaps

The `format` constraint keyword is registered against no format in this
crate, and the emptiness is the declared position rather than an omission.
`format` takes a namespaced name, the only name any published artifact
carries is `agent-ix:plain-text`, and no published artifact states the
language that name checks: `common.schema.json` does not define it, FR-029
says only that the name is namespaced, and no fixture pins a rejected value.
Registering a check would be this backend deciding a cross-language
validation rule that belongs to the constraint vocabulary. Every `format`
operand therefore raises `agent-ix.rust-backend.UNKNOWN_FORMAT` and stops
generation until a definition is published.

The set of capabilities this crate admits is empty, and the emptiness is a
stated decision rather than an omission. `consumer-policy.schema.json` is
sealed and carries no capability member, and the published `rust` row of
`target-contracts.json` declares no capability list, so there is no
published input a non-empty set could be read from. That is GAP-007 in
`conformance/contract-gaps.json`, owned by issue #9. It follows that a
required extension naming any capability is rejected, and that a
`required: false` extension is preserved whatever its identity — see
`decide_extension`.

`SourceLocusPath::try_new` enforces the published relative path language.
Every constructed path is traversal-free and contains no line terminators
(issue #56). The published pattern still requires lookahead (GAP-002).

## Numbers in untyped members

Turn on the `float_roundtrip` feature of `serde_json` in the consuming build.
Without it `serde_json` can parse a number with many digits, or a large
exponent, to a neighbour of the nearest value, and the difference depends on
whether another crate of the build turns on `arbitrary_precision`. With
`float_roundtrip` on, both builds read the same number.

With `arbitrary_precision`, `serde_json` itself turns an object headed by
`$serde_json::private::Number` into a number when it parses text to a `Value`.
Read such a document from text straight into the generated type.

## Licence

AGPL-3.0-or-later. The repository `LICENSE` is carried verbatim beside this file.
