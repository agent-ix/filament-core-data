# Typed exports

`generate --target java` writes Java types for a data model. They read and write
the model's JSON with Jackson. `generate --target csharp` writes C# types that
read it with Corvus.JsonSchema and check it against the model's JSON Schema.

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

The types carry no validators: check a value against the model's JSON Schema
(`--target json-schema`) when you need constraints enforced.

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
