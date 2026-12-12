/** Declarations for the semantic decorator implementations (FR-053). */

export declare const STATE: Readonly<Record<string, symbol>>;
export declare const PATTERNS: Readonly<Record<string, RegExp>>;
export declare const UNKNOWN_POLICIES: readonly string[];
export declare const DEFAULT_KINDS: readonly string[];
export declare const EDGE_CATEGORIES: readonly string[];
export declare const EDGE_VOCABULARY: Readonly<
	Record<string, Readonly<{ category: string; inverse?: string }>>
>;
export declare const PART_OF: "part_of";
export declare const REPEATABLE: ReadonlySet<string>;
export declare const VOCABULARY: readonly string[];
export declare const $decorators: Record<string, Record<string, unknown>>;
