# Typed exports

`generate --target java` writes Java types for a data model. They read and write
the model's JSON with Jackson. `generate --target csharp` writes C# types that
read it with Corvus.JsonSchema and check it against the model's JSON Schema.
`generate --target c99` writes C99 types of a fixed size that read, check and
write it with no heap.

## Install the pinned tools

```sh
make export-toolchain
```

This downloads the JDK, the .NET SDK, both generators and their packages into
`${XDG_CACHE_HOME:-$HOME/.cache}/filament-core-data/export-toolchain/` and checks
each file against `crates/export-toolchain/export-toolchain.lock`. macOS on arm64
and Linux on x64 are supported.

## Generate Java

```sh
cargo run -p agent-ix-semantic-compiler -- generate \
  --target java --ir model.ir.json --out-root generated/java
```

The output is `pom.xml` and `src/main/java/ix/<org>/<name>/`. The types need
Java 17 and `jackson-databind` 2.23.1.

## Read and write Java values

Use the package's mapper, `<Name>Json.mapper()`. It refuses a fraction read as
an integer, a number read as text, a duplicate member and trailing tokens. A
default `ObjectMapper` accepts some of these and changes the value.

```java
ObjectMapper mapper = ConfigServiceJson.mapper();
Settings settings = mapper.readValue(json, Settings.class);
```

| Model | Java |
|---|---|
| record | class |
| union | sealed interface with one record per variant |
| string enumeration | enum |
| scalar, sequence or map type | record around its value |
| nullable member | `Nullable<T>`: `null` is absent, `Nullable.nil()` is an explicit null |
| integer, number | `BigInteger`, `BigDecimal` |
| decimal, date, date-time, uuid, bytes | `String`, as written |
| any value | `JsonNode` |

The types carry no validators: a `Date` of `2026-02-30` is read without an
error. Check a value against the model's JSON Schema (`--target json-schema`)
when you need constraints or the form of a date, date-time, uuid, decimal or
bytes text enforced.

## Generate C#

```sh
cargo run -p agent-ix-semantic-compiler -- generate \
  --target csharp --ir model.ir.json --out-root generated/csharp
```

The output is `Ix.<Org>.<Name>.csproj`, `packages.lock.json` and one `*.cs` file
or more for each type of the model. The project targets `net10.0` and
references `Corvus.Text.Json` 5.8.15. `dotnet restore --locked-mode` takes
exactly the packages of the lock.

`fetch` needs `unzip` on the path for the generator's package.

## Read and check C# values

`ParseValue` reads JSON without checking it. `EvaluateSchema()` gives the
verdict of the model's JSON Schema, with `format` asserted.

```csharp
var settings = Settings.ParseValue(json);
if (!settings.EvaluateSchema())
{
    throw new InvalidDataException("not a Settings value");
}
```

A type whose name the generated code uses itself (for example `Kind`, `Match`,
`Equals` or a C# keyword) is named `<Name>Model`.

| Model | C# |
|---|---|
| record | struct with a property per member; an absent member is `Undefined` |
| union | struct with `Match` and `TryGetAs<Union><Variant>` |
| nullable member | struct that is the value or JSON `null` |
| sequence, map | `EnumerateArray()`, `EnumerateObject()` |
| bare string, boolean, date, uuid, any | a type of the model type's name |

A `default` of the model is not applied: an absent member stays `Undefined`.
The package also has an `Extension` type for the IR extension envelope.

The values are views of the parsed document. Writing a value back writes the
JSON that was read.

## Generate C99

```sh
cargo run -p agent-ix-semantic-compiler -- generate \
  --target c99 --ir model.ir.json --out-root generated/c99 \
  --c99-bounds bounds.json
```

The output is `<package>.h`, `<package>.c`, `agx_runtime.h` and `agx_runtime.c`.
They use the C library only, never the heap, and need no installed tools.

## Bound the C99 types

Every type has a fixed size. A capacity comes from the model where the model
bounds the member (`maxLength`, the upper multiplicity, `enumValues`, a fixed
format, a pattern without a loop, integer bounds, decimal precision), and from
the bounds file otherwise. A member with neither is refused by name.

```json
{
  "stringBytes": 256, "bytes": 256, "items": 16, "mapEntries": 16,
  "depth": 32, "nodes": 64, "rawJsonBytes": 1024, "maxStructBytes": 1048576,
  "overrides": {
    "ix://agent-ix/config-service/Settings/<field>": { "items": 128 }
  }
}
```

| Key | Bounds |
|---|---|
| `stringBytes`, `bytes` | UTF-8 bytes of a text, bytes of a binary value |
| `items`, `mapEntries` | elements of a sequence, entries of a map |
| `nodes` | the pool of a recursive type |
| `depth` | the nesting the reader admits; needed only for recursion or an any value |
| `rawJsonBytes` | an any value, or the unknown members of an open record |
| `maxStructBytes` | the largest type the request accepts |
| `overrides` | the capacities of one type, field or variant, without `depth` |

An override above the bound of the model is refused. The header states each
capacity of a text, byte, sequence or map type, and where it comes from.

## Read, check and write C99 values

```c
static agent_ix_config_service_Settings settings;
agx_error error;
char out[4096];
size_t written;

if (!agent_ix_config_service_Settings_decode(json, strlen(json), &settings, &error) ||
    !agent_ix_config_service_Settings_encode(&settings, out, sizeof out, &written, &error)) {
  fprintf(stderr, "%s: %s\n", error.path, error.reason);
}
```

`decode` refuses what `validate` refuses. A value the model may admit and the
type cannot hold has the code `agent-ix.instance.CAPACITY_EXCEEDED`. A package
with a recursive type also takes a `<package>_pools` argument: zero it before
its first use.

| Model | C99 |
|---|---|
| record | struct |
| union | `kind` and a C union `as` |
| enumeration | `int32_t` with named constants |
| optional or nullable member | the value and an `agx_presence`: absent, null or present |
| integer | `int64_t`, or its decimal digits where the range does not fit |
| number, float32 | `double`, `float` |
| decimal, date, date-time, uuid, string | a length and UTF-8 bytes |
| sequence, map | a length and an array |
| recursive member | `uint32_t` index into a pool |
| any value, unknown members | JSON text |

`maxStructBytes` is worth setting: capacities multiply through nested sequences.
