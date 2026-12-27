// Keep relation-carrier 0.5.0 tied to the published semantic-core 0.4.5 input.
import "../legacy/0.4.5/main.tsp";

using TypeSpec.JsonSchema;
using AgentIx.Semantic.Core;

@jsonSchema("https://schemas.agent-ix.org/semantic-core/0.5.0/")
namespace AgentIx.Semantic.RelationCarrier;

/** The complete source span of a relationship declaration. */
model RelationSourceSpan {
  ...OmitProperties<SourceLocus, "endLine" | "endColumn">;
  @minValue(1) endLine: int32;
  @minValue(1) endColumn: int32;
}

/** A located relationship declaration with a normalized bound at each end. */
@id("RelationDecl.json")
model LocatedRelationDecl {
  name: Identifier;
  verb: Identifier;
  category: EdgeCategory;
  composite?: boolean;
  target: SemanticId;
  sourceMultiplicity: Multiplicity;
  /** The target-end bound. */
  multiplicity: Multiplicity;
  sourceSpan: RelationSourceSpan;
}
