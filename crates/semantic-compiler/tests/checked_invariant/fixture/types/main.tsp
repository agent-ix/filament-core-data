using AgentIx.Semantic.Decorators;
namespace AgentIx.Semantic;

@clause("filament", "HasTest", "self.verified implies self.testCount > 0")
model Requirement {
  verified: boolean;
  testCount: integer;
}

@clause("filament", "HasTest", "self.testCount > 1")
model Other {
  testCount: integer;
}
