// The fixed public descriptor interfaces emitted in identity.ts.
pub(super) const HEADER: &str = r###"/**
 * The semantic identity of everything this package renders, and the contract
 * data a TypeScript type cannot carry: roles, unknown policies, units,
 * relationship descriptors, and extensions at type and field level.
 *
 * Identities are copied from the semantic document verbatim. They are never
 * minted, shortened or re-cased here: an identity that moves when a display
 * name changes is exactly the defect `conformance/defects.json` records as
 * DEF-PROTO-008, and the generated identifier moving while the identity does not
 * is what makes such a rename visible.
 *
 * This module imports nothing, so a consumer reading identity data reaches no
 * validator.
 */

/** One extension the document declares, at any of its three levels. */
export interface ExtensionDescriptor {
	readonly identity: string;
	readonly version: string;
	readonly required: boolean;
	readonly capability?: string;
	readonly payload: unknown;
}

/** One relationship a record declares. Rendered here and nowhere else. */
export interface RelationshipDescriptor {
	readonly identity: string;
	readonly verb: string;
	readonly category: string;
	readonly composite: boolean;
	readonly target: string;
	readonly lower: number;
	/** `null` where the document declares no upper bound. */
	readonly upper: number | null;
}

/** One operation parameter, or an operation's return. */
export interface FieldDescriptor {
	readonly identity: string;
	readonly name: string;
	readonly typeRef: string;
	readonly optional: boolean;
	readonly nullable: boolean;
	readonly collection: boolean;
	readonly lower: number;
	readonly upper: number | null;
}

/**
 * One operation a record declares, as data.
 *
 * No executable function is generated for it: the generated surface is data,
 * and an operation is contract data a consumer may dispatch on.
 */
export interface OperationDescriptor {
	readonly identity: string;
	readonly name: string;
	readonly params: readonly FieldDescriptor[];
	readonly returns: {
		readonly typeRef: string;
		readonly nullable: boolean;
		readonly lower: number;
		readonly upper: number | null;
	} | null;
	readonly pre: readonly string[];
	readonly post: readonly string[];
}

/**
 * One clause a type declares, with its text carried opaquely.
 *
 * The text is not parsed. `agent-ix/filament-contract-ir#52` owns clause
 * semantics, and the IR carries the text without parsing it.
 */
export interface ClauseDescriptor {
	readonly identity: string;
	readonly language: string;
	readonly clauseId: string;
	readonly text: string;
	readonly sourceSpan: {
		readonly path: string;
		readonly startLine: number;
		readonly startColumn: number;
	} | null;
}

/** One enum or union member, including its semantic identity. */
export interface VariantDescriptor {
	readonly identity: string;
	readonly name: string;
	readonly payloadType: string;
}

/** One constraint's semantic identity and operands. */
export interface ConstraintDescriptor {
	readonly identity: string;
	readonly keyword: string;
	readonly appliesTo: string;
	readonly diagnosticCode: string;
	readonly operands: unknown;
}

/**
 * One field's declared default.
 *
 * The kind is carried for every field. The value is carried wherever the kind
 * is not `none`, including for a `representation` or a `migration` default that
 * the generated validator deliberately does not apply.
 */
export interface DefaultDescriptor {
	readonly kind: string;
	readonly value: unknown;
}

/** One observed value the document carries. */
export interface OccurrenceDescriptor {
	readonly identity: string;
	readonly definition: string;
	/** Copied verbatim from the document; not a clock this backend read. */
	readonly observedAt: string;
	readonly value: unknown;
}

"###;

// The descriptor interfaces included with construct metadata and populations.
pub(super) const CONSTRUCT_HEADER: &str = r###"/** One transition of a state machine: state names, trigger operation name. */
export interface TransitionDescriptor {
	readonly identity: string;
	readonly from: string;
	readonly to: string;
	readonly trigger: string;
	readonly guard?: string;
	readonly emits: readonly string[];
}

/** One step of a process. */
export interface StepDescriptor {
	readonly identity: string;
	readonly name: string;
	readonly stepKind: string;
	readonly consumes: readonly string[];
	readonly emits: readonly string[];
}

/** One term of a domain's vocabulary. */
export interface TermDescriptor {
	readonly term: string;
	readonly doc: string;
}

/**
 * An operation's frame and its inline clauses. The clause text is Quire the
 * document states; this package carries it and evaluates none.
 */
export interface OperationContractDescriptor {
	readonly frame?: {
		readonly modifies: readonly string[];
		readonly creates: readonly string[];
		readonly deletes: readonly string[];
	};
	readonly pre?: readonly { readonly language: string; readonly text: string }[];
	readonly post?: readonly { readonly language: string; readonly text: string }[];
}

/** One population: a named instance extent, bound by its own `kind`. */
export interface PopulationDescriptor {
	readonly identity: string;
	readonly displayName: string;
	readonly kind: { readonly module: string; readonly name: string };
	readonly members: readonly string[];
	readonly extent: "closed" | "open";
}

"###;
