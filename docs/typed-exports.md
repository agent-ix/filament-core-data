# Java export

`generate --target java` writes Java types for a data model. They read and write
the model's JSON with Jackson.

## Install the pinned tools

```sh
make export-toolchain
```

This downloads the JDK, the generator and its jars into
`${XDG_CACHE_HOME:-$HOME/.cache}/filament-core-data/export-toolchain/` and checks
each file against `crates/export-toolchain/export-toolchain.lock`. macOS on arm64
and Linux on x64 are supported.

## Generate

```sh
cargo run -p agent-ix-semantic-compiler -- generate \
  --target java --ir model.ir.json --out-root generated/java
```

The output is `pom.xml` and `src/main/java/ix/<org>/<name>/`. The types need
Java 17 and `jackson-databind` 2.23.1.

## Read and write values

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
