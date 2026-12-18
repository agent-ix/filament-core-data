# @agent-ix/quire-record

Import `@agent-ix/quire-record` from TypeSpec to use
`AgentIx.Quire.CoreRecord`. Load `@agent-ix/quire-record/CoreRecord.json`
in a Draft 2020-12 validator with format assertions enabled. The schema
stays open so a module can add properties and narrow the shared fields.
Check local closure after composing the root properties.

The npm package starts at `0.1.0`. Its release number is independent of
the record contract and the enterprise profile. Pin the record to `1.0.0`
for this schema, including when installing the `0.1.1` package.

Bundle routing requires `type`. An explicit archetype override may supply
the type when absent. A relationship always needs a target. Filament
also requires its type. Readers that allow omission default it to
`references` only when the local schema allows that.

## Domain classification

The enterprise domain owns two versions of its profile. Their allowed values
apply only when selected.

- `@agent-ix/quire-record/profiles/enterprise-2.0.0.json` (version `2.0.0`)
  admits the generic information classification levels `public`,
  `internal`, `confidential` and `restricted`. Every business uses the same
  levels rather than defining its own.
- `@agent-ix/quire-record/profiles/enterprise.json` (version `1.0.0`) admits
  `staff` and `leadership`. It stays so existing pins keep resolving while
  records move to `2.0.0`.

For example, the module manifest selects the generic levels with this pin.

```yaml
core_record:
  version: 1.0.0
  profile:
    owner: agent-ix/spec-objects-enterprise
    id: enterprise
    version: 2.0.0
```

Resolve the entire tuple exactly and reject unsupported pins. The object's
profile takes precedence over the artifact's. A module without a pin retains
its local constraints on top of the v1 record. When migrating, rename metadata
`audience` to `classification`. Preserve explicitly owned payload fields.

Rust consumers pin a full Git revision of `agent-ix-semantic-schema`. The
`CORE_RECORD`, `ENTERPRISE_PROFILE` and `ENTERPRISE_PROFILE_V2` constants
provide the same JSON bytes offline. The core record follows its own version sequence. Adding an optional
field increments the minor version. Tightening a constraint increments the
major version.
