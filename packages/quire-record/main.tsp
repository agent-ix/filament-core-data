import "@typespec/json-schema";

using TypeSpec.JsonSchema;

namespace AgentIx.Quire;

/** Shared Quire metadata. A module may add fields and narrow these constraints. */
@jsonSchema("https://schemas.agent-ix.org/quire-record/1.1.0/CoreRecord.json")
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

  /** Who answers for the record: a record reference or a plain name, alone or with a steward. */
  owner?: NonEmptyText | {
    owner: NonEmptyText;
    steward?: NonEmptyText;
  };

  /** How far the content can be relied on. A `sourced` record names its source. */
  sourcing?:
    | {
        state: "sourced";
        source: NonEmptyText;
      }
    | {
        state: "proposed" | "confirmed";
        source?: NonEmptyText;
      };

  relationships?: {
    @minLength(1)
    target: string;

    @minLength(1)
    type?: string;
  }[];
}

@minLength(1)
scalar NonEmptyText extends string;
