import { execFileSync } from "node:child_process";
import {
	mkdtempSync,
	mkdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { expect, it } from "vitest";
import { generateFiles } from "./native-compiler-cli";

const prefix = `ix:${"/"}${"/"}agent-ix/detector`;

const scalar = (name: string, kind: string) => ({
	identity: `${prefix}/type/${name}`,
	displayName: name,
	kind: "scalar",
	roles: [],
	constraints: [],
	extensions: [],
	unknownPolicy: "reject",
	scalar: kind,
});

const defaults = {
	count: 3.5,
	stage: "draft",
	active: true,
	missing: null,
	nested: [1, { label: "open", absent: null }],
	options: { primary: ["a", false], secondary: null },
	list: [null, false, { label: "array element" }],
};

function defaultProbe(name: string, typeRef: string) {
	const identity = `${prefix}/${name}`;
	return {
		identity,
		displayName: name,
		kind: "record",
		roles: [],
		constraints: [],
		extensions: [],
		unknownPolicy: "reject",
		fields: Object.entries(defaults).map(([field, defaultValue]) => ({
			identity: `${identity}/${field}`,
			name: field,
			typeRef,
			multiplicity: field === "list" ? { lower: 0 } : { lower: 0, upper: 1 },
			presence: field === "count" ? "required" : "optional",
			nullable: true,
			defaultKind: "semantic",
			defaultValue,
		})),
	};
}

const origin = {
	source: {
		sourceIdentity: prefix + "/source/typespec",
		path: "model.tsp",
		startLine: 1,
		startColumn: 1,
	},
};
const document = {
	contractVersion: "2.0.0",
	canonicalization: { algorithm: "rfc8785-v1" },
	source: {
		identity: `${prefix}/source/typespec`,
		version: "1.0.0",
		dialect: "typespec",
	},
	package: {
		identity: "agent-ix/detector",
		version: "1.0.0",
		mappingVersions: ["1.0.0"],
		profileVersions: ["1.0.0"],
	},
	types: [
		scalar("Blob", "bytes"),
		{
			...scalar("BoundedBlob", "bytes"),
			constraints: [
				{
					identity: `${prefix}/constraint/BoundedBlob-minLength`,
					keyword: "minLength",
					operands: { value: 2 },
					appliesTo: `${prefix}/type/BoundedBlob`,
				},
				{
					identity: `${prefix}/constraint/BoundedBlob-maxLength`,
					keyword: "maxLength",
					operands: { value: 3 },
					appliesTo: `${prefix}/type/BoundedBlob`,
				},
			],
		},
		{
			...scalar("NonEmptyBlob", "bytes"),
			constraints: [
				{
					identity: `${prefix}/constraint/NonEmptyBlob-nonEmpty`,
					keyword: "nonEmpty",
					operands: {},
					appliesTo: `${prefix}/type/NonEmptyBlob`,
				},
			],
		},
		{
			...scalar("ChosenBlob", "bytes"),
			constraints: [
				{
					identity: `${prefix}/constraint/ChosenBlob-enumValues`,
					keyword: "enumValues",
					operands: { values: ["AP8="] },
					appliesTo: `${prefix}/type/ChosenBlob`,
				},
			],
		},
		{
			identity: `${prefix}/type/Holder`,
			displayName: "Holder",
			kind: "record",
			roles: [],
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			fields: [
				{
					identity: `${prefix}/field/Holder-data`,
					name: "data",
					typeRef: `${prefix}/type/Blob`,
					multiplicity: { lower: 1, upper: 1 },
					presence: "required",
					nullable: false,
				},
			],
		},
		scalar("Text", "string"),
		{
			identity: `${prefix}/type/Choice`,
			displayName: "Choice",
			kind: "union",
			roles: [],
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			variants: [
				{
					identity: `${prefix}/variant/a`,
					name: "a",
					payloadType: `${prefix}/type/Text`,
				},
				{ identity: `${prefix}/variant/b`, name: "b" },
			],
		},
		{
			identity: `${prefix}/type/RetainedChoice`,
			displayName: "RetainedChoice",
			kind: "union",
			roles: [],
			constraints: [],
			extensions: [],
			unknownPolicy: "preserve",
			variants: [
				{
					identity: `${prefix}/variant/retained-a`,
					name: "a",
					payloadType: `${prefix}/type/Text`,
				},
				{ identity: `${prefix}/variant/retained-b`, name: "b" },
			],
		},
		scalar("Unconstrained", "any"),
		defaultProbe("NativeDefaults", "ix://filament/native/JsonObject"),
		defaultProbe("LocalDefaults", `${prefix}/type/Unconstrained`),
		{
			identity: `${prefix}/PresenceProbe`,
			displayName: "PresenceProbe",
			kind: "record",
			roles: [],
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			fields: [
				{
					name: "items",
					typeRef: `${prefix}/type/Text`,
					multiplicity: { lower: 0 },
					presence: "required",
					nullable: false,
				},
				{
					name: "tags",
					typeRef: `${prefix}/type/Text`,
					multiplicity: { lower: 1 },
					presence: "optional",
					nullable: false,
				},
				{
					name: "must",
					typeRef: `${prefix}/type/Unconstrained`,
					multiplicity: { lower: 1, upper: 1 },
					presence: "required",
					nullable: true,
				},
				{
					name: "maybe",
					typeRef: `${prefix}/type/Unconstrained`,
					multiplicity: { lower: 0, upper: 1 },
					presence: "optional",
					nullable: true,
				},
			].map((field) => ({
				identity: `${prefix}/PresenceProbe/${field.name}`,
				...field,
			})),
		},
	].map((type) => ({
		...type,
		origin,
		constraints: type.constraints.map((constraint) => ({
			...constraint,
			origin,
			diagnosticCode: "agent-ix.fixture." + constraint.keyword,
		})),
		...("fields" in type
			? {
					fields: type.fields?.map((field) => ({
						defaultKind: "none",
						...field,
						multiplicity: {
							ordered: false,
							unique: false,
							...field.multiplicity,
						},
						origin,
						...("constraints" in field && Array.isArray(field.constraints)
							? {
									constraints: field.constraints.map((constraint) => ({
										...constraint,
										origin,
										diagnosticCode: "agent-ix.fixture." + constraint.keyword,
									})),
								}
							: {}),
					})),
				}
			: {}),
		...("variants" in type
			? { variants: type.variants?.map((variant) => ({ ...variant, origin })) }
			: {}),
	})),
	occurrences: [],
	extensions: [],
	constructs: [],
};

/** Trace: TC-646, TC-648, TC-649, TC-653, TC-1863, TC-1864, FR-032-AC-9, FR-054-AC-4, FR-054-AC-5, FR-054-AC-9, FR-054-AC-22, FR-106-AC-1, FR-106-AC-2. */
it("TC-648 / TC-653 generated Rust preserves presence and unconstrained defaults alongside Bytes and unions", () => {
	const files = generateFiles("rust", document);
	expect(files.get("Cargo.toml")).toContain('serde = { version = "=1.0.228"');
	expect(files.get("Cargo.toml")).not.toContain("serde_json");

	const directory = mkdtempSync(join(tmpdir(), "fcd-rust-bytes-union-"));
	try {
		for (const [relative, text] of files) {
			const path = join(directory, relative);
			mkdirSync(dirname(path), { recursive: true });
			writeFileSync(path, text);
		}
		const manifest = join(directory, "Cargo.toml");
		writeFileSync(
			manifest,
			`${readFileSync(manifest, "utf8")}\n[dev-dependencies]\nserde_json = "=1.0.151"\n`,
		);
		const testPath = join(directory, "tests/wire.rs");
		mkdirSync(dirname(testPath), { recursive: true });
		writeFileSync(
			testPath,
			String.raw`
//! Wire behavior of the generated Bytes and union types.
use agent_ix_detector::{Blob, BoundedBlob, Choice, ChosenBlob, Holder, LocalDefaults, NativeDefaults, NonEmptyBlob, PresenceProbe, RetainedChoice, Text};
use agent_ix_detector::support::Bytes;

#[test]
fn bytes_are_canonical_octets() {
    for (octets, wire) in [
        (vec![], ""),
        (vec![0], "AA=="),
        (vec![0, 255], "AP8="),
        (vec![255, 239], "/+8="),
        (vec![1, 2, 3], "AQID"),
        (vec![1, 2, 3, 4], "AQIDBA=="),
    ] {
        let value = Bytes::new(octets.clone());
        assert_eq!(serde_json::to_string(&value).unwrap(), format!("\"{wire}\""));
        assert_eq!(serde_json::from_str::<Bytes>(&format!("\"{wire}\"")).unwrap().as_slice(), octets);
    }
    for invalid in ["AB==", "AP9=", "AP8", "AP8==", "AA=", "AA", "A===", "AA==AA==", "A P8=", "AP8=\n", "-_8=", "AP8= ", "=AA="] {
        assert!(serde_json::from_str::<Bytes>(&format!("\"{invalid}\"")).is_err(), "accepted {invalid:?}");
    }
}

#[test]
fn bytes_bounds_count_octets_and_record_fields_use_the_blob_wire() {
    assert!(serde_json::from_str::<BoundedBlob>(r#""AQID""#).is_ok());
    assert!(serde_json::from_str::<BoundedBlob>(r#""AP8=""#).is_ok());
    assert!(serde_json::from_str::<BoundedBlob>(r#""AA==""#).is_err());
    assert!(serde_json::from_str::<BoundedBlob>(r#""AQIDBA==""#).is_err());
    assert!(serde_json::from_str::<NonEmptyBlob>(r#""AA==""#).is_ok());
    assert!(serde_json::from_str::<NonEmptyBlob>(r#""""#).is_err());
    assert!(serde_json::from_str::<ChosenBlob>(r#""AP8=""#).is_ok());
    assert!(serde_json::from_str::<ChosenBlob>(r#""AA==""#).is_err());
    for wire in [r#"{"data":"AP8="}"#, r#"{"data":"AQIDBA=="}"#, r#"{"data":""}"#] {
        let value: Holder = serde_json::from_str(wire).unwrap();
        assert_eq!(serde_json::to_string(&value).unwrap(), wire);
    }
    assert!(serde_json::from_str::<Holder>(r#"{"data":"AP8"}"#).is_err());
    let blob = Blob::try_new(Bytes::new(vec![0, 255])).unwrap();
    assert_eq!(serde_json::to_string(&blob).unwrap(), r#""AP8=""#);
}

#[test]
fn union_is_adjacent_and_unit_value_is_absent() {
    let a = Choice::A(Text::try_new("x".to_owned()).unwrap());
    let b = Choice::B;
    assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"kind":"a","value":"x"}"#);
    assert_eq!(serde_json::to_string(&b).unwrap(), r#"{"kind":"b"}"#);
    assert_eq!(serde_json::from_str::<Choice>(r#"{"kind":"a","value":"x"}"#).unwrap(), a);
    assert_eq!(serde_json::from_str::<Choice>(r#"{"value":"x","kind":"a"}"#).unwrap(), a);
    assert_eq!(serde_json::from_str::<Choice>(r#"{"kind":"b"}"#).unwrap(), b);
    for invalid in [r#"{}"#, r#"{"kind":"c"}"#, r#"{"a":"x"}"#, r#"{"kind":"a"}"#, r#"{"kind":"a","value":1}"#, r#"{"kind":"b","value":"x"}"#, r#"{"kind":"b","value":null}"#, r#"{"kind":"b","extra":1}"#] {
        assert!(serde_json::from_str::<Choice>(invalid).is_err(), "accepted {invalid}");
    }
}

#[test]
fn retained_union_preserves_the_adjacent_unknown_variant() {
    let known = RetainedChoice::B;
    assert_eq!(serde_json::to_string(&known).unwrap(), r#"{"kind":"b"}"#);
    assert_eq!(serde_json::from_str::<RetainedChoice>(r#"{"kind":"b"}"#).unwrap(), known);
    assert!(serde_json::from_str::<RetainedChoice>(r#"{"kind":"b","value":null}"#).is_err());
    let unknown = r#"{"kind":"other","value":{"x":1}}"#;
    let retained = serde_json::from_str::<RetainedChoice>(unknown).unwrap();
    assert_eq!(serde_json::to_string(&retained).unwrap(), unknown);
    let reordered = serde_json::from_str::<RetainedChoice>(r#"{"value":"x","kind":"a"}"#).unwrap();
    assert_eq!(reordered, RetainedChoice::A(Text::try_new("x".to_owned()).unwrap()));
}

#[test]
fn presence_and_null_are_independent_of_the_lower_bound() {
    use serde_json::{json, from_value, to_value};

    for input in [
        json!({"items": [], "must": null}),
        json!({"items": [], "must": null, "maybe": null, "tags": ["red"]}),
        json!({"items": [], "must": 3, "maybe": "draft"}),
        json!({"items": ["first"], "must": true, "maybe": [1, 2]}),
        json!({"items": [], "must": {"stage": "draft"}}),
    ] {
        let parsed: PresenceProbe = from_value(input.clone()).unwrap();
        assert_eq!(to_value(parsed).unwrap(), input);
    }
    for input in [
        json!({"must": null}),
        json!({"items": []}),
        json!({"items": [], "must": null, "tags": []}),
    ] {
        assert!(from_value::<PresenceProbe>(input.clone()).is_err(), "accepted {input}");
    }
}

#[test]
fn native_and_local_unconstrained_defaults_preserve_their_json_values() {
    use serde_json::{json, from_value, to_value, Value};

    let declared: Value = serde_json::from_str(r#"${JSON.stringify(defaults)}"#).unwrap();
    assert_eq!(to_value(from_value::<NativeDefaults>(json!({})).unwrap()).unwrap(), declared);
    assert_eq!(to_value(from_value::<LocalDefaults>(json!({})).unwrap()).unwrap(), declared);

    let supplied = json!({"count": null, "stage": null, "list": []});
    let mut expected = declared;
    expected["count"] = Value::Null;
    expected["stage"] = Value::Null;
    expected["list"] = json!([]);
    assert_eq!(to_value(from_value::<NativeDefaults>(supplied.clone()).unwrap()).unwrap(), expected);
    assert_eq!(to_value(from_value::<LocalDefaults>(supplied).unwrap()).unwrap(), expected);
}
`,
		);
		try {
			execFileSync(
				"cargo",
				[
					"test",
					"--offline",
					"-j",
					"4",
					"--test",
					"wire",
					"--",
					"--test-threads=4",
				],
				{
					cwd: directory,
					encoding: "utf8",
					stdio: "pipe",
				},
			);
		} catch (error) {
			const failed = error as { stdout?: Buffer; stderr?: Buffer };
			throw new Error(
				`${failed.stdout?.toString() ?? ""}\n${failed.stderr?.toString() ?? String(error)}`,
			);
		}
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
}, 120000);
