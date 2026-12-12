import "@typespec/json-schema";

using TypeSpec.JsonSchema;

namespace AgentIx.Quire;

/** Shared Quire metadata. A module may add fields and narrow these constraints. */
@jsonSchema("https://schemas.agent-ix.org/quire-record/1.0.0/CoreRecord.json")
model CoreRecord {
  @minLength(1)
  type: string;

  id?: string;

  @format("uuid")
  uuid?: string;

  title?: string;
  classification?: string;
  status?: string;
  updated?: plainDate;
  relationships?: {
    @minLength(1)
    target: string;

    @minLength(1)
    type?: string;
  }[];
}
