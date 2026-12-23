# @agent-ix/quire-record

Import `@agent-ix/quire-record` from TypeSpec to use
`AgentIx.Quire.CoreRecord`. Load `@agent-ix/quire-record/CoreRecord.json`
in a Draft 2020-12 validator with format assertions enabled. The schema
stays open so a module can add properties and narrow the shared fields.
Check local closure after composing the root properties.

The npm package starts at `0.1.0`. Its release number is independent of
the record contract and the enterprise profile. Two versions of the record
contract ship:

- `@agent-ix/quire-record/CoreRecord.json` (version `1.1.0`) is the current
  schema. It adds the optional `owner` and `sourcing`.
- `@agent-ix/quire-record/CoreRecord-1.0.0.json` (version `1.0.0`) has neither.
  It stays so existing pins keep resolving.

Bundle routing requires `type`. An explicit archetype override may supply
the type when absent. A relationship always needs a target. Filament
also requires its type. Readers that allow omission default it to
`references` only when the local schema allows that.

## Owner

`owner` says who answers for the record. It takes one string, or an owner with a
steward:

```yaml
owner: TEAM-PLATFORM
```

```yaml
owner:
  owner: TEAM-PLATFORM
  steward: PERSON-ADA
```

Each string is a record reference, written like a relationship target, or a
plain name such as `ada`. The schema accepts both and does not check that a
reference resolves. A module can still declare its own typed `owner`.

## Sourcing

`sourcing` says how far the record's content can be relied on.

```yaml
sourcing:
  state: sourced
  source: https://example.org/policy
```

| `state` | Meaning | `source` |
| --- | --- | --- |
| `sourced` | Taken from the named source. | Required |
| `proposed` | Designed or inferred, and not confirmed. | Optional |
| `confirmed` | Confirmed by a person who can answer for it. | Optional |

`source` is a record reference, a URL or a citation. A record without `sourcing`
makes no claim.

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

For example, the module manifest selects the generic levels with this pin. Pin a
record version that your Quire version embeds.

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
`CORE_RECORD`, `CORE_RECORD_V1_0`, `ENTERPRISE_PROFILE` and
`ENTERPRISE_PROFILE_V2` constants provide the same JSON bytes offline. The core
record follows its own version sequence. Adding an optional field increments
the minor version. Tightening a constraint increments the major version.
