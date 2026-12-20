using AgentIx.Semantic.Decorators;
namespace AgentIx.Semantic;

@clause("filament", "Ready", "self.ready and count(x in M::workflows where x.ready) = 1")
@clause("filament", "Before", "n >= 0")
@clause("filament", "After", "result = n")
@clause("filament", "Changed", "self.ready = flag and pre(self.ready) != self.ready")
@clause("filament", "Optional", "n >= 0")
@clause("filament", "Nullable", "result = n")
model Workflow {
  @identityField
  id: integer;
  ready: boolean;
}

@operations("Workflow")
interface WorkflowOperations {
  @pre("Before")
  @post("After")
  probe(n: integer): integer;

  @post("Changed")
  set(flag: boolean): void;

  @pre("Optional")
  optional(n?: integer): void;

  @post("Nullable")
  nullable(n: integer): integer | null;
}

@clause("filament", "Ready", "not self.ready")
model Other {
  ready: boolean;
}
