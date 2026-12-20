using AgentIx.Semantic.Decorators;
namespace AgentIx.Semantic;

@minValue(-9007199254740993)
@maxValue(9007199254740993)
scalar ProbeValue extends int64;

@clause("filament", "Ready", "self.class and count(x in M::workflows where x.class) = 1")
@clause("filament", "Before", "n >= 0")
@clause("filament", "After", "result = n")
@clause("filament", "Changed", "self.class = flag and pre(self.class) != self.class")
@clause("filament", "FloatArgument", "true")
@clause("filament", "TimestampResult", "true")
model Workflow {
  @identityField
  id: integer;
  `class`: boolean;
}

@operations("Workflow")
interface WorkflowOperations {
  @pre("Before")
  @post("After")
  probe(n: ProbeValue): ProbeValue;

  @post("Changed")
  set(flag: boolean): void;

  @pre("FloatArgument")
  sample(value: float64): void;

  @post("TimestampResult")
  observedAt(): utcDateTime;
}

@clause("filament", "Ready", "not self.class")
model Other {
  @identityField
  id: integer;
  `class`: boolean;
}

@clause("filament", "Measurement", "true")
model Measurement {
  @identityField
  id: integer;
  sample: float64;
  observedAt: utcDateTime;
}

@clause("ocl", "Foreign", "foreign")
model Foreign {
  `class`: boolean;
}

@clause("filament", "Present", "true")
model Presence {
  @identityField
  id: integer;
  note?: string | null;
}

@operations("Presence")
interface PresenceOperations {
  observe(): void;
}
