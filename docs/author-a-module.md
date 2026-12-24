# Author a module with the semantic compiler

This guide takes you from a compiler release to working Rust, TypeScript,
Python and JSON Schema outputs for your own declarations. You need no checkout
of this repository and no account.

## Supported hosts

| Host | Bundle | Lowest glibc |
|---|---|---|
| `x86_64-linux` | `semantic-compiler-0.1.0-x86_64-linux.tar.gz` | 2.35 |

Use a POSIX shell with the usual file commands. Setup and use of the bundle
need these tools on `PATH`:

| Command | Needs |
|---|---|
| Download, verification and extraction | `curl`, `sha256sum`, `tar`, `gzip` |
| Setup | CPython 3.13 |
| `compile` for a TypeSpec package | Node.js 26 |
| `compile` for a spec bundle, and `inspect` | Nothing else |
| `module-declarations` | Nothing else. With `--typespec`, Node.js 26 |
| `generate` for `rust`, `typescript` and `json-schema` | Nothing else |
| `generate` for `python-pydantic-v2` | CPython 3.13 and the setup command |

Node.js must be major version 26 and Python must be CPython 3.13. The TypeSpec
compiler, the Biome formatter and the Python generator are in the bundle.

## Download and verify

The public location is the GitHub release `semantic-compiler-v0.1.0` of
`agent-ix/filament-core-data`. The public download is pending the publication
decision, so these addresses answer only after that release is published.

Start in an empty directory. The other commands in this guide run from the same
directory.

```sh download
curl --fail --fail-early --location --remote-name-all \
  https://github.com/agent-ix/filament-core-data/releases/download/semantic-compiler-v0.1.0/semantic-compiler-0.1.0-x86_64-linux.tar.gz \
  https://github.com/agent-ix/filament-core-data/releases/download/semantic-compiler-v0.1.0/SHA256SUMS
```

Extraction runs only when the checksum matches.

```sh verify
sha256sum --check --ignore-missing SHA256SUMS &&
  tar -xzf semantic-compiler-0.1.0-x86_64-linux.tar.gz
```

The checksum detects a damaged or altered download. It gives no protection
against someone who can replace the whole release.

## Set up

This command binds the bundled Python packages to your CPython 3.13. It
downloads nothing. You can move the directory afterwards without running it
again.

```sh setup
python3.13 -I -m venv --without-pip semantic-compiler-0.1.0-x86_64-linux/python
```

Put the two commands on `PATH`.

```sh environment
export PATH="$PWD/semantic-compiler-0.1.0-x86_64-linux/bin:$PATH"
```

## Declare a type in TypeSpec

A TypeSpec package has a manifest and one or more source directories. The
compiler reads declarations from the namespace `AgentIx.Semantic`. The decorators
come with the compiler.

```sh typespec-package
mkdir -p readings/types
cat > readings/package-manifest.json <<'JSON'
{
  "contractVersion": "1.0.0",
  "package": { "identity": "example/readings", "version": "1.0.0" },
  "schemaDialect": "https://json-schema.org/draft/2020-12/schema",
  "sourceRoots": ["types"],
  "exports": [],
  "imports": [],
  "profiles": [
    {
      "name": "default",
      "version": "1.0.0",
      "exports": [],
      "targets": ["json-schema"],
      "mappings": [],
      "options": {},
      "compatibilityPosture": "additive"
    }
  ],
  "targets": ["json-schema"],
  "mappings": [],
  "extensions": []
}
JSON
cat > readings/types/main.tsp <<'TSP'
using AgentIx.Semantic.Decorators;

namespace AgentIx.Semantic;

@minLength(1)
scalar SensorCode extends string;

@role("agent-ix:entity")
model Reading {
  sensor: SensorCode;
  note?: string;
}
TSP
```

## Declare a type in a spec bundle

A spec bundle is a directory of Markdown documents. A module defines the object
types that the documents use, so this route needs both. The module `sensors`
defines the object type `reading`, and the bundle `station` has one document of
that type.

```sh module
mkdir -p sensors/schemas sensors/typespec
cat > sensors/manifest.yaml <<'YAML'
manifest_version: 1.0.0
name: sensors
version: 0.1.0
description: One object type for a sensor reading
semantic:
  contract_version: 1.0.0
  package: example/sensors
  exports: [reading]
  imports: {}
  targets: [json-schema]
  mappings: [typed-table]
  compatibility_posture: additive
  legacy_forms: warning
archetypes: []
grammars: []
artifact_types: []
lint_rules: []
object_types:
- name: reading
  roles: [domain-object]
  allowed_links: {}
  data_schema:
    schema: schemas/Reading.json
  body_extraction:
    yield_pattern:
      match:
        id: { from: frontmatter_field, path: [id], required: true }
        title: { from: frontmatter_field, path: [title], required: true }
        type: { from: frontmatter_field, path: [type], required: true }
        properties: { from: section_body, after_heading: Properties, required: true }
YAML
cat > sensors/schemas/Reading.json <<'JSON'
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://example.org/sensors/0.1.0/Reading.json",
  "type": "object",
  "properties": {
    "fields": {
      "type": "array",
      "minItems": 1,
      "items": { "$ref": "https://schemas.agent-ix.org/semantic-core/0.4.6/FieldDecl.json" }
    }
  },
  "required": ["fields"]
}
JSON
cat > sensors/typespec/main.tsp <<'TSP'
import "@typespec/json-schema";
import "@agent-ix/semantic-core";

using TypeSpec.JsonSchema;

@jsonSchema("https://example.org/sensors/0.1.0/")
namespace Example.Sensors;

model Reading {
  @minItems(1) fields: AgentIx.Semantic.Core.FieldDecl[];
}
TSP
```

```sh spec-bundle
mkdir -p station/spec/functional
cat > station/spec/spec.md <<'MD'
---
type: master-requirements
name: station
org: example
title: "Station"
---
# Station
MD
cat > station/spec/functional/FR-001-reading.md <<'MD'
---
id: FR-001
title: Reading
object: reading
type: reading
---

# FR-001: Reading

## Description

One value that a sensor reports.

## Properties

| Field | Type | Multiplicity | Constraints |
|-------|------|--------------|-------------|
| sensor | String | 1 | minLength: 1 |
| note | String | 0..1 | |
MD
```

## Compile and inspect

Both routes write one Semantic IR document. `inspect` reads it back and lists
its types.

```sh compile
semantic-compiler compile --package readings --entrypoint types/main.tsp --out readings.ir.json
semantic-compiler compile --dialect spec-bundle --package station --module sensors --out station.ir.json
```

```sh inspect
semantic-compiler inspect --ir readings.ir.json
semantic-compiler inspect --ir station.ir.json
```

## Prepare the module's own declarations

`module-declarations` turns the object types of a module into a Semantic IR
document and a map from each registered name to its generated type. The schemas
of `sensors` refer to semantic-core, which is an npm package. This bundle goes with
`@agent-ix/semantic-core` 0.4.6, which is made for the TypeSpec version in the
bundle. Its public download is pending the publication decision, so this address
answers only after that version is published.

```sh semantic-core
curl --fail --location --remote-name https://registry.npmjs.org/@agent-ix/semantic-core/-/semantic-core-0.4.6.tgz
mkdir -p semantic-core
tar -xzf semantic-core-0.4.6.tgz -C semantic-core --strip-components=1
```

Read the declarations from the module's JSON Schemas, or from its TypeSpec
source with `--typespec`. That option takes the source, the `main.tsp` of
semantic-core and the namespace to read. It refuses a semantic-core package for
another TypeSpec version and names both versions.

```sh declarations
module-declarations sensors --release-version 0.1.0 semantic-core/generated/json-schema > sensors-schemas.json
module-declarations sensors --release-version 0.1.0 --typespec sensors/typespec/main.tsp semantic-core/main.tsp Example.Sensors \
  semantic-core/generated/json-schema > sensors-typespec.json
```

The result has the document under `ir` and the map under `bindings`.
[Native module declarations](module-declarations.md) describes both.

## Generate

Each target writes one directory. The manifest file lists what was generated.

```sh generate
for model in readings station; do
  semantic-compiler generate --ir "$model.ir.json" --target rust --out-root "out/$model/rust" --manifest "out/$model-rust.json"
  semantic-compiler generate --ir "$model.ir.json" --target typescript --out-root "out/$model/typescript" --manifest "out/$model-typescript.json"
  semantic-compiler generate --ir "$model.ir.json" --target python-pydantic-v2 --out-root "out/$model/python/reading_model" --manifest "out/$model-python.json"
  semantic-compiler generate --ir "$model.ir.json" --target json-schema --out-root "out/$model/json-schema" --manifest "out/$model-json-schema.json"
done
```

## Use the outputs

Each example is a program that accepts or refuses one JSON file. The rule under
test is that `sensor` is not empty.

```sh values
printf '{"sensor":"T-100"}\n' > valid.json
printf '{"sensor":""}\n' > invalid.json
```

Set `model` to `readings` or `station`, and `value` to `valid.json` or
`invalid.json`, before you run a consumer.

### Rust

You need Cargo and Rust 1.85 or later.

```sh rust-consumer
for model in readings station; do
  mkdir -p "use/$model/rust/src"
  cat > "use/$model/rust/Cargo.toml" <<TOML
[package]
name = "use-reading"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
reading-model = { package = "example-$model", path = "../../../out/$model/rust" }
serde_json = "=1.0.157"
TOML
  cat > "use/$model/rust/src/main.rs" <<'RS'
use reading_model::Reading;

fn main() {
    let path = std::env::args().nth(1).expect("a JSON file");
    let text = std::fs::read_to_string(path).expect("a readable file");
    match serde_json::from_str::<Reading>(&text) {
        Ok(_) => println!("accepted"),
        Err(error) => {
            eprintln!("refused: {error}");
            std::process::exit(1);
        }
    }
}
RS
done
```

```sh rust-run
cargo run --quiet --manifest-path "use/$model/rust/Cargo.toml" -- "$value"
```

### TypeScript

You need Node.js and the npm packages `typescript` 7.1.2 and, for the JSON
Schema example, `ajv` 8.20.0.

```sh typescript-consumer
for model in readings station; do
  mkdir -p "use/$model/typescript"
  tsc --strict --target ES2022 --module NodeNext --moduleResolution NodeNext \
    --outDir "use/$model/typescript/reading-model" "out/$model/typescript"/*.ts
  cat > "use/$model/typescript/package.json" <<'JSON'
{ "private": true, "type": "module" }
JSON
  cat > "use/$model/typescript/use.js" <<'JS'
import { readFileSync } from "node:fs";
import { validateReading } from "./reading-model/index.js";

const result = validateReading(JSON.parse(readFileSync(process.argv[2], "utf8")));
if (result.ok) {
  console.log("accepted");
} else {
  console.error(`refused: ${JSON.stringify(result.errors)}`);
  process.exitCode = 1;
}
JS
done
```

```sh typescript-run
node "use/$model/typescript/use.js" "$value"
```

### Python

You need Python 3.13 and `pydantic` 2.12.5 in an environment of your own.

```sh python-consumer
for model in readings station; do
  mkdir -p "use/$model/python"
  cat > "use/$model/python/use.py" <<'PY'
import sys
from pathlib import Path

from pydantic import ValidationError
from reading_model import Reading

try:
    Reading.model_validate_json(Path(sys.argv[1]).read_text())
except ValidationError as error:
    sys.exit(f"refused: {error}")
print("accepted")
PY
done
```

```sh python-run
PYTHONPATH="out/$model/python" python "use/$model/python/use.py" "$value"
```

### JSON Schema

Any JSON Schema 2020-12 validator works. This example uses `ajv` on Node.js.

```sh json-schema-consumer
for model in readings station; do
  mkdir -p "use/$model/json-schema"
  cat > "use/$model/json-schema/use.mjs" <<'JS'
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import Ajv from "ajv/dist/2020.js";

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const [directory, value] = process.argv.slice(2);
const ajv = new Ajv({ strict: false });
for (const file of readdirSync(directory)) {
  if (file !== "index.json") ajv.addSchema(read(join(directory, file)));
}
const { $id } = read(join(directory, "Reading.json"));
if (ajv.validate($id, read(value))) {
  console.log("accepted");
} else {
  console.error(`refused: ${ajv.errorsText()}`);
  process.exitCode = 1;
}
JS
done
```

```sh json-schema-run
node "use/$model/json-schema/use.mjs" "out/$model/json-schema" "$value"
```

## When a command refuses

A refused input keeps an existing output file as it was. The command prints a
diagnostic code, the place in your file when it is known, and a reason. A missing
or wrong prerequisite is named in the message. If the message names the setup
command, run it again with CPython 3.13.

## Licences

The compiler is under AGPL-3.0-or-later. In the bundle, `LICENSE` gives its terms
and the `notices` directory gives those of each component it carries. The
corresponding source is `semantic-compiler-0.1.0-source.tar` in the same release,
plus `agent-ix/quire-rs` and `agent-ix/ix-trace-rs` at the commits that its
`Cargo.lock` names.
