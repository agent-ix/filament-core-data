//! Module-qualified state machines authored as TypeSpec decorator applications.

use agent_ix_semantic_ir::vocabulary::{Member, Presence, Shape};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use super::{construct_entry, slug, ConstructKind, Decorator, Lowerer, Node, INVALID_ARGUMENT};

impl Lowerer<'_> {
    #[implements("FR-052-AC-22", "FR-053-AC-21")]
    pub(super) fn lower_state_machine(
        &mut self,
        model: &Node,
        binding: &Decorator,
        transitions: &[&Decorator],
        definition: &mut Value,
    ) -> Option<()> {
        let span = binding.span.as_ref()?;
        let key = ConstructKind {
            module: self.string_argument(binding, 0)?.to_owned(),
            name: self.string_argument(binding, 1)?.to_owned(),
        };
        let field_name = self.string_argument(binding, 2)?;
        let construct = match &self.constructs {
            Ok(constructs) => constructs
                .get(&key)
                .filter(|entry| entry.declaration.shape == Shape::StateMachine),
            Err(message) => {
                let message = message.clone();
                self.refuse(Some(span), INVALID_ARGUMENT, message);
                return None;
            }
        };
        let Some(construct) = construct else {
            self.refuse(
                Some(span),
                INVALID_ARGUMENT,
                format!(
                    "the supplied modules declare no state-machine kind {}/{}",
                    key.module, key.name
                ),
            );
            return None;
        };
        let entry = match construct_entry(construct) {
            Ok(entry) => entry,
            Err(error) => {
                self.refuse(Some(span), INVALID_ARGUMENT, error.to_string());
                return None;
            }
        };
        if construct.declaration.presence(Member::Operations) == Presence::Required
            && definition.get("operations").is_none()
        {
            definition["operations"] = json!([]);
        }
        let fields = definition["fields"].as_array()?;
        let Some(field) = fields.iter().find(|field| field["name"] == field_name) else {
            self.refuse(
                Some(span),
                INVALID_ARGUMENT,
                format!("@stateMachine names unknown field {field_name}"),
            );
            return None;
        };
        let enumeration = model
            .members
            .iter()
            .filter_map(|index| self.packet.nodes.get(*index))
            .find(|member| member.name.as_deref() == Some(field_name))
            .and_then(|property| property.type_ref)
            .and_then(|index| self.packet.nodes.get(index))
            .filter(|node| {
                node.kind == "Enum"
                    && self
                        .plan
                        .types
                        .get(&node.id)
                        .is_some_and(|identity| field["typeRef"] == *identity)
            });
        let Some(enumeration) = enumeration else {
            self.refuse(
                Some(span),
                INVALID_ARGUMENT,
                "@stateMachine requires a field whose declared type is a local enumeration",
            );
            return None;
        };
        let owner = slug(model.name.as_deref()?).ok()?;
        let mut states = Vec::new();
        let mut by_name = BTreeMap::new();
        for member in enumeration
            .members
            .iter()
            .filter_map(|index| self.packet.nodes.get(*index))
        {
            let name = member.name.as_deref()?;
            let member_span = member.span.as_ref().unwrap_or(span);
            let identity = match self.package.state_identity(&owner, name) {
                Ok(identity) => identity,
                Err(error) => {
                    self.refuse(
                        Some(member_span),
                        "agent-ix.compiler.UNSLUGGABLE_NAME",
                        error.to_string(),
                    );
                    return None;
                }
            };
            states.push(
                json!({"identity": identity, "name": name, "origin": self.origin(member_span)}),
            );
            by_name.insert(name, identity);
        }
        let transitions = transitions
            .iter()
            .enumerate()
            .filter_map(|(position, application)| {
                self.state_transition(application, &owner, position, &by_name, definition)
            })
            .collect::<Vec<_>>();
        let identity = definition["identity"].as_str()?.to_owned();
        let mut locus = self.origin(span)["source"].clone();
        locus["endLine"] = span.end_line.into();
        locus["endColumn"] = span.end_column.into();
        self.state_field_spans.insert(identity, locus);
        definition["stateField"] = field["identity"].clone();
        definition["kind"] = entry["kind"].clone();
        definition["states"] = states.into();
        definition["transitions"] = transitions.into();
        self.used_constructs.entry(key).or_insert(entry);
        Some(())
    }

    fn state_transition(
        &mut self,
        application: &Decorator,
        owner: &str,
        position: usize,
        states: &BTreeMap<&str, String>,
        definition: &Value,
    ) -> Option<Value> {
        let span = application.span.as_ref()?;
        let from = self.string_argument(application, 0)?;
        let trigger = self.string_argument(application, 1)?;
        let to = self.string_argument(application, 2)?;
        let operation = definition["operations"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|operation| operation["name"] == trigger);
        let (Some(from_id), Some(to_id), Some(operation)) =
            (states.get(from), states.get(to), operation)
        else {
            self.refuse(
                Some(span),
                INVALID_ARGUMENT,
                format!(
                    "@transition names an unknown state or operation in {from} -{trigger}-> {to}"
                ),
            );
            return None;
        };
        let identity = match self.package.transition_identity(owner, position) {
            Ok(identity) => identity,
            Err(error) => {
                self.refuse(
                    Some(span),
                    "agent-ix.compiler.UNSLUGGABLE_NAME",
                    error.to_string(),
                );
                return None;
            }
        };
        let mut transition = json!({
            "identity": identity, "from": from_id, "trigger": operation["identity"],
            "to": to_id, "emits": [], "origin": self.origin(span)
        });
        if application.arguments.len() > 3 {
            let guard = self.string_argument(application, 3)?;
            if !definition["clauses"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|clause| clause["clauseId"] == guard)
            {
                self.refuse(
                    Some(span),
                    INVALID_ARGUMENT,
                    format!("@transition names unknown guard {guard}"),
                );
                return None;
            }
            transition["guard"] = guard.into();
        }
        Some(transition)
    }
}
