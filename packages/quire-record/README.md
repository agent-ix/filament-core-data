# @agent-ix/quire-record

Import `@agent-ix/quire-record` from TypeSpec to use
`AgentIx.Quire.CoreRecord`. Load `@agent-ix/quire-record/CoreRecord.json`
in a Draft 2020-12 validator with format assertions enabled. The schema
stays open so a module can add properties and narrow the shared fields.
Check local closure after composing the root properties.

The npm package starts at `0.1.0`. Its release number is independent of
the record contract and the enterprise profile. Pin both to `1.0.0` for
this schema, including when installing the `0.1.1` package.

Bundle routing requires `type`. An explicit archetype override may supply
the type when absent. A relationship always needs a target. Filament
also requires its type. Readers that allow omission default it to
`references` only when the local schema allows that.

## Domain classification

The enterprise domain owns `@agent-ix/quire-record/profiles/enterprise.json`.
Its allowed values apply only when selected. For example, the module
manifest can select the profile with this pin.

```yaml
core_record:
  version: 1.0.0
  profile:
    owner: agent-ix/spec-objects-enterprise
    id: enterprise
    version: 1.0.0
```

Resolve the entire tuple exactly and reject unsupported pins. The object's
profile takes precedence over the artifact's. A module without a pin retains
its local constraints on top of the v1 record. When migrating, rename metadata
`audience` to `classification`. Preserve explicitly owned payload fields.

Rust consumers pin a full Git revision of `agent-ix-semantic-schema`. The
`CORE_RECORD` and `ENTERPRISE_PROFILE` constants provide the same JSON bytes
offline. The core record follows its own version sequence. Adding an optional
field increments the minor version. Tightening a constraint increments the
major version.
