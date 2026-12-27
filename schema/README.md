# @agent-ix/semantic-schema

[![Discord](https://img.shields.io/badge/Discord-Join%20us-5865F2?logo=discord&logoColor=white)](https://discord.gg/k8DVhuYBR2)
[![License](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue)](#license)

@agent-ix/semantic-schema is the set of JSON Schema (draft 2020-12) documents for
the filament-core-data semantic package contracts. It holds the schema for the
filament module manifest, including its optional `semantic` block, and the schemas
for the semantic IR and the compiler's request and output documents.

You load a document into any draft 2020-12 validator to check a manifest or contract
document before you use it. The package is data only, with no build step and no runtime
dependency.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/agent-ix/filament-core-data/main/schema/docs/images/hero-dark.svg">
  <img alt="A validator checks that a module manifest supplies manifest_version, name and version." src="https://raw.githubusercontent.com/agent-ix/filament-core-data/main/schema/docs/images/hero-light.svg">
</picture>

## Getting started

```sh
npm install @agent-ix/semantic-schema
```

Use `semantic/v2/` in the installed package for the current compiler and module
contracts. The package also carries the original 0.6.0 bundle under
`semantic/v1/`. The same directories are under `schema/` in the source tree.

## Usage

This script validates a module manifest with Ajv. Run `npm install ajv` first and
save the script as an ES module, for example `validate.mjs`.

```js
import Ajv2020 from "ajv/dist/2020.js";
import { readFileSync } from "node:fs";

const dir = "node_modules/@agent-ix/semantic-schema/semantic/v2";
const load = (file) => JSON.parse(readFileSync(`${dir}/${file}`, "utf8"));

const ajv = new Ajv2020({ strict: false });
const validate = ajv.compile(load("module-manifest.schema.json"));

console.log(validate({ manifest_version: "1.0.0", name: "billing", version: "1.0.0" })); // true
console.log(validate({ name: "billing" })); // false
console.log(validate.errors[0].message); // must have required property 'manifest_version'
```

## Reference

| Document | What it describes |
| --- | --- |
| `module-manifest.schema.json` | The filament module manifest, including its optional `semantic` block. |
| `module-semantic-block.schema.json` | The `semantic` block: the fields a module declares to describe itself as a semantic-core package. |
| `package-manifest.schema.json` | The semantic package manifest. |
| `compiler-request.schema.json` | The compiler request. |
| `output-manifest.schema.json` | The compiler output manifest. |
| `target-contract.schema.json` | The generated target contract. |
| `mapping.schema.json` | A semantic mapping. |
| `profile.schema.json` | A representation profile. |
| `representation.schema.json` | The representation contract. |
| `consumer-policy.schema.json` | The semantic consumer policy. |
| `compatibility-report.schema.json` | The semantic compatibility report. |
| `semantic-ir.schema.json` | The semantic IR (contract version 2.0.0). |
| `common.schema.json` | The common types the other documents share. |
| `construct-vocabulary.json` | The construct vocabulary. |

The module manifest requires `manifest_version`, `name` and `version`. The `semantic`
block requires `contract_version` and `package`.

Each document's `$id` has the form
`https://schemas.agent-ix.org/filament-core-data/<segment>/<file>`. Choose the
complete directory for the producer you are reading. The segment distinguishes
the schema bundles even when two documents both declare IR contract version
`2.0.0`. Legacy v1 includes the clause language `quire`, the native clock
`ix://quire/native/Clock` and unit identities under `ix://quire/unit/`.
The corresponding v2 forms use `filament`. Upgrade readers before changing
writers and retain the old pinned reader for existing v1 data.
[CHANGELOG.md](https://github.com/agent-ix/filament-core-data/blob/main/schema/CHANGELOG.md)
lists what each package version changed.

## Contributing

Read [CONTRIBUTING.md](https://github.com/agent-ix/filament-core-data/blob/main/CONTRIBUTING.md)
and [CLA.md](https://github.com/agent-ix/filament-core-data/blob/main/CLA.md).

## License

Licensed under [AGPL-3.0-or-later](https://github.com/agent-ix/filament-core-data/blob/main/LICENSE).
