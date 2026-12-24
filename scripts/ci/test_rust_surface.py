"""Unit tests of the Rust surface check (CON-6.6, CON-6.6a). Run: python3 -m unittest discover -s scripts/ci -p 'test_rust_surface.py'"""
import copy
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import rust_surface  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]


def function(*arguments, output="menura_core::Handle"):
    """A described function with the given argument types."""
    return {
        "kind": "function",
        "origin": "menura_core::load",
        "signature": {"sig": {"inputs": [[str(index), kind] for index, kind in enumerate(arguments)], "output": output}},
    }


def handle():
    """A described struct with one field, two methods and two traits."""
    return {
        "kind": "struct",
        "origin": "menura_core::Handle",
        "generics": {},
        "fields": {"warnings": {"item": "menura_contracts::Diagnostic"}},
        "methods": {
            "catalog_schema": {"sig": {"output": "menura_contracts::CatalogSchemaDocument"}},
            "model": {"sig": {"output": "menura_model::InternalModel"}},
        },
        "traits": ["core::Clone", "core::Debug"],
    }


def base_surface():
    return {
        "load": function("bytes"),
        "Handle": handle(),
        "InternalModel": {"kind": "struct", "origin": "menura_model::InternalModel", "fields": {}, "methods": {}},
    }


class SurfaceChangesTest(unittest.TestCase):
    """CON-6.6: the surface at the latest release tag is kept."""

    def setUp(self):
        self.base = rust_surface.without_internal_model(base_surface())

    def test_con_6_6_the_internal_model_is_not_part_of_the_baseline(self):
        self.assertNotIn("InternalModel", self.base)
        self.assertNotIn("model", self.base["Handle"]["methods"])
        self.assertIn("catalog_schema", self.base["Handle"]["methods"])

    def test_con_6_6_an_unchanged_surface_passes(self):
        head = rust_surface.without_internal_model(base_surface())
        self.assertEqual(rust_surface.changes(self.base, head), [])

    def test_con_6_6_removing_the_internal_model_passes(self):
        head = base_surface()
        del head["InternalModel"]
        del head["Handle"]["methods"]["model"]
        self.assertEqual(rust_surface.changes(self.base, head), [])

    def test_con_6_6_additions_pass(self):
        head = copy.deepcopy(self.base)
        head["describe"] = function("bytes")
        head["Handle"]["fields"]["options"] = {"item": "menura_core::LoadOptions"}
        head["Handle"]["methods"]["warnings"] = {"sig": {}}
        head["Handle"]["traits"].append("core::PartialEq")
        self.assertEqual(rust_surface.changes(self.base, head), [])

    def test_con_6_6_a_field_added_to_an_exhaustive_struct_fails(self):
        self.base["Handle"]["exhaustive"] = True
        head = copy.deepcopy(self.base)
        head["Handle"]["fields"]["options"] = {"item": "menura_core::LoadOptions"}
        self.assertEqual(rust_surface.changes(self.base, head), ["Handle: field options added to an exhaustive struct"])

    def test_con_6_6_a_variant_added_to_an_exhaustive_enum_fails(self):
        before = {"kind": "enum", "origin": "menura_contracts::Dialect", "generics": {}, "exhaustive": True,
                  "non_exhaustive": False, "variants": {"Duckdb": {}}, "methods": {}, "traits": []}
        after = copy.deepcopy(before)
        after["variants"]["Postgres"] = {}
        self.assertEqual(rust_surface.changes({"Dialect": before}, {"Dialect": after}),
                         ["Dialect: variant Postgres added to an exhaustive enum"])

    def test_con_6_6_becoming_non_exhaustive_passes(self):
        self.base["Handle"]["exhaustive"] = True
        head = copy.deepcopy(self.base)
        head["Handle"].update(exhaustive=False, non_exhaustive=True)
        self.assertEqual(rust_surface.changes(self.base, head), [])

    def test_con_6_6_an_addition_in_the_release_that_becomes_non_exhaustive_fails(self):
        self.base["Handle"]["exhaustive"] = True
        head = copy.deepcopy(self.base)
        head["Handle"].update(exhaustive=False, non_exhaustive=True)
        head["Handle"]["fields"]["options"] = {"item": "menura_core::LoadOptions"}
        self.assertEqual(rust_surface.changes(self.base, head), ["Handle: field options added to an exhaustive struct"])

    def test_con_6_6_a_private_field_added_to_an_exhaustive_struct_fails(self):
        self.base["Handle"]["exhaustive"] = True
        head = copy.deepcopy(self.base)
        head["Handle"].update(exhaustive=False, non_exhaustive=False)
        self.assertEqual(rust_surface.changes(self.base, head), ["Handle: private member added to an exhaustive struct"])

    def test_con_6_6_a_removed_item_fails(self):
        head = copy.deepcopy(self.base)
        del head["load"]
        self.assertEqual(rust_surface.changes(self.base, head), ["load: removed"])

    def test_con_6_6_a_changed_signature_fails(self):
        head = copy.deepcopy(self.base)
        head["load"] = function("bytes", "options")
        self.assertEqual(rust_surface.changes(self.base, head), ["load: signature changed"])

    def test_con_6_6_a_changed_kind_fails(self):
        head = copy.deepcopy(self.base)
        head["Handle"] = {"kind": "enum", "origin": "menura_core::Handle"}
        self.assertEqual(rust_surface.changes(self.base, head), ["Handle: kind changed from struct to enum"])

    def test_con_6_6_a_removed_or_changed_member_fails(self):
        head = copy.deepcopy(self.base)
        head["Handle"]["fields"]["warnings"] = {"item": "menura_contracts::CompileErrorDocument"}
        del head["Handle"]["methods"]["catalog_schema"]
        head["Handle"]["traits"] = ["core::Debug"]
        self.assertEqual(
            rust_surface.changes(self.base, head),
            [
                "Handle: field warnings changed",
                "Handle: method catalog_schema removed",
                "Handle: implementation of core::Clone removed",
            ],
        )

    def test_con_6_6_a_moved_definition_is_not_a_change(self):
        head = copy.deepcopy(self.base)
        head["Handle"]["origin"] = "menura_contracts::Handle"
        self.assertEqual(rust_surface.changes(self.base, head), [])


class HeadSurfaceTest(unittest.TestCase):
    """CON-6.6: the surface at HEAD is documented and does not expose the internal model."""

    def test_con_6_6_an_item_that_exposes_the_internal_model_fails(self):
        lib = "//! # Supported surface\n//!\n//! [`load`], [`Handle`] and [`InternalModel`].\n"
        problems = rust_surface.head_problems(base_surface(), lib)
        self.assertEqual(
            problems,
            [
                "Handle: exposes the internal model (menura_model)",
                "InternalModel: exposes the internal model (menura_model)",
            ],
        )

    def test_con_6_6_the_documentation_lists_exactly_the_root_items(self):
        lib = "//! # Supported surface\n//!\n//! [`load`] and [`describe`].\n//!\n//! # Example\n//! [`Handle`]\n"
        surface = {"load": function("bytes"), "Handle": rust_surface.without_internal_model(base_surface())["Handle"]}
        self.assertEqual(
            rust_surface.head_problems(surface, lib),
            [
                "Handle: exported at the root of core but not listed in its documentation",
                "describe: listed in the documentation of core but not exported at its root",
            ],
        )

    def test_con_6_6_the_crate_documentation_lists_the_root_exports_of_core(self):
        lib = (ROOT / rust_surface.LIB).read_text(encoding="utf-8")
        exported = set()
        for statement in lib.split("pub use ")[1:]:
            names = statement.split(";")[0]
            names = names.split("{", 1)[1].rstrip("}") if "{" in names else names.rsplit("::", 1)[1]
            exported.update(name.strip() for name in names.split(",") if name.strip())
        self.assertNotIn("InternalModel", exported)
        self.assertEqual(rust_surface.documented_items(lib), exported)


def rustdoc_struct(attributes, kind):
    return {"attrs": attributes, "inner": {"struct": {"kind": kind}}}


class ExhaustivenessTest(unittest.TestCase):
    """CON-6.6: which structs and enums can be built or matched outside their crate."""

    def test_con_6_6_non_exhaustive_is_read_in_both_attribute_forms(self):
        plain = {"plain": {"fields": [1], "has_stripped_fields": False}}
        self.assertFalse(rust_surface.exhaustive(rustdoc_struct(["non_exhaustive"], plain)))
        self.assertFalse(rust_surface.exhaustive(rustdoc_struct(["#[non_exhaustive]"], plain)))
        self.assertTrue(rust_surface.exhaustive(rustdoc_struct([{"other": "#[serde(deny_unknown_fields)]"}], plain)))

    def test_con_6_6_a_struct_with_a_private_field_is_not_exhaustive(self):
        self.assertFalse(rust_surface.exhaustive(rustdoc_struct([], {"plain": {"fields": [1], "has_stripped_fields": True}})))
        self.assertFalse(rust_surface.exhaustive(rustdoc_struct([], {"tuple": [1, None]})))
        self.assertTrue(rust_surface.exhaustive(rustdoc_struct([], {"tuple": [1, 2]})))

    def test_con_6_6_an_enum_without_the_attribute_is_exhaustive(self):
        enum = {"attrs": [], "inner": {"enum": {"has_stripped_variants": False}}}
        self.assertTrue(rust_surface.exhaustive(enum))


class Corpus:
    """A rustdoc JSON fixture of `core` and `contracts`: items are added by name, and `core`
    exports the names given to `export` at its root."""

    def __init__(self):
        self.documents = {
            crate: {"root": 0, "index": {"0": {"id": 0, "inner": {"module": {"items": []}}}}, "paths": {}}
            for crate in ("menura_core", "menura_contracts")
        }
        self.next_id = 1
        self.ids = {}

    def new_id(self):
        self.next_id += 1
        return self.next_id

    def add(self, crate, name, inner, attributes=(), visibility="public"):
        identifier = self.new_id()
        document = self.documents[crate]
        document["index"][str(identifier)] = {
            "id": identifier, "name": name, "visibility": visibility, "attrs": list(attributes), "inner": inner,
        }
        document["paths"][str(identifier)] = {"crate_id": 0, "path": [crate, name]}
        self.ids[(crate, name)] = identifier
        return identifier

    def type_of(self, crate, name, from_crate="menura_core"):
        """A type naming `<crate>::<name>`, as a document of `from_crate` writes it."""
        identifier = self.ids[(crate, name)]
        if crate != from_crate:
            external = self.new_id()
            self.documents[from_crate]["paths"][str(external)] = {"crate_id": 1, "path": [crate, name]}
            identifier = external
        return {"resolved_path": {"path": name, "id": identifier, "args": None}}

    def field(self, crate, name, field_type, visibility="public"):
        return self.add(crate, name, {"struct_field": field_type}, visibility=visibility)

    def implementation(self, crate, methods, trait=None):
        items = [self.add(crate, name, {"function": signature}, visibility=visibility)
                 for name, signature, visibility in methods]
        return self.add(crate, "", {"impl": {"is_synthetic": False, "blanket_impl": None, "trait": trait,
                                             "items": items}})

    def struct(self, crate, name, fields=(), attributes=(), impls=(), private_fields=False):
        kind = {"plain": {"fields": list(fields), "has_stripped_fields": private_fields}}
        return self.add(crate, name, {"struct": {"kind": kind, "impls": list(impls)}}, attributes)

    def enum(self, crate, name, variants=(), attributes=()):
        identifiers = [self.add(crate, variant, {"variant": {"kind": {"tuple": list(fields)}}})
                       for variant, fields in variants]
        return self.add(crate, name, {"enum": {"variants": identifiers, "impls": []}}, attributes)

    def export(self, *names):
        document = self.documents["menura_core"]
        for crate, name in names:
            identifier = self.ids[(crate, name)]
            if crate != "menura_core":
                external = self.new_id()
                document["paths"][str(external)] = {"crate_id": 1, "path": [crate, name]}
                identifier = external
            use = self.add("menura_core", name, {"use": {"id": identifier, "name": name}})
            document["index"]["0"]["inner"]["module"]["items"].append(use)

    def problems(self):
        return rust_surface.exhaustive_surface_types(rust_surface.reachable_types(rust_surface.Crates(self.documents)))


NON_EXHAUSTIVE = ["#[non_exhaustive]"]
CONTRACTS = "menura_contracts"


def fails(name, kind="struct"):
    article = "a struct" if kind == "struct" else "an enum"
    return f"{name}: {article} of the supported surface that is not #[non_exhaustive]"


class NonExhaustiveSurfaceTest(unittest.TestCase):
    """CON-6.6a: every struct and enum of the supported surface is `#[non_exhaustive]`."""

    def setUp(self):
        self.corpus = Corpus()

    def test_con_6_6a_an_exhaustive_root_struct_fails(self):
        self.corpus.struct(CONTRACTS, "Token")
        self.corpus.export((CONTRACTS, "Token"))
        self.assertEqual(self.corpus.problems(), [fails("menura_contracts::Token")])

    def test_con_6_6a_an_exhaustive_root_enum_fails(self):
        self.corpus.enum("menura_core", "CompileResult", [("Plan", [])])
        self.corpus.export(("menura_core", "CompileResult"))
        self.assertEqual(self.corpus.problems(), [fails("menura_core::CompileResult", "enum")])

    def test_con_6_6a_a_type_named_by_a_public_field_fails(self):
        self.corpus.struct(CONTRACTS, "Engine")
        engine = self.corpus.field(CONTRACTS, "engine", self.corpus.type_of(CONTRACTS, "Engine", CONTRACTS))
        self.corpus.struct(CONTRACTS, "CatalogSchemaDocument", [engine], NON_EXHAUSTIVE)
        self.corpus.export((CONTRACTS, "CatalogSchemaDocument"))
        self.assertEqual(self.corpus.problems(), [fails("menura_contracts::Engine")])

    def test_con_6_6a_a_type_named_by_a_variant_fails(self):
        self.corpus.struct(CONTRACTS, "PlanOutcome")
        plan = self.corpus.field(CONTRACTS, "0", self.corpus.type_of(CONTRACTS, "PlanOutcome", CONTRACTS))
        self.corpus.enum(CONTRACTS, "Outcome", [("Plan", [plan])], NON_EXHAUSTIVE)
        self.corpus.export((CONTRACTS, "Outcome"))
        self.assertEqual(self.corpus.problems(), [fails("menura_contracts::PlanOutcome")])

    def test_con_6_6a_a_type_named_by_a_function_signature_fails(self):
        self.corpus.struct("menura_core", "Handle", attributes=NON_EXHAUSTIVE)
        self.corpus.struct("menura_core", "LoadOptions")
        signature = {"sig": {"inputs": [["options", {"borrowed_ref": {"type": self.corpus.type_of("menura_core", "LoadOptions")}}]],
                             "output": {"resolved_path": {"path": "Result", "id": 999,
                                                          "args": {"angle_bracketed": {"args": [{"type": self.corpus.type_of("menura_core", "Handle")}]}}}}}}
        self.corpus.add("menura_core", "load", {"function": signature})
        self.corpus.export(("menura_core", "load"))
        self.assertEqual(self.corpus.problems(), [fails("menura_core::LoadOptions")])

    def test_con_6_6a_a_type_named_by_a_public_method_fails(self):
        self.corpus.struct(CONTRACTS, "Sha256Hash")
        method = ("hash", {"sig": {"output": self.corpus.type_of(CONTRACTS, "Sha256Hash")}}, "public")
        implementation = self.corpus.implementation("menura_core", [method])
        self.corpus.struct("menura_core", "Handle", attributes=NON_EXHAUSTIVE, impls=[implementation], private_fields=True)
        self.corpus.export(("menura_core", "Handle"))
        self.assertEqual(self.corpus.problems(), [fails("menura_contracts::Sha256Hash")])

    def test_con_6_6a_a_type_named_through_another_surface_type_fails(self):
        self.corpus.enum(CONTRACTS, "Step")
        step = self.corpus.field(CONTRACTS, "step", self.corpus.type_of(CONTRACTS, "Step", CONTRACTS))
        self.corpus.struct(CONTRACTS, "Decision", [step], NON_EXHAUSTIVE)
        decisions = self.corpus.field(CONTRACTS, "decisions", {"resolved_path": {
            "path": "Vec", "id": 998, "args": {"angle_bracketed": {"args": [{"type": self.corpus.type_of(CONTRACTS, "Decision", CONTRACTS)}]}}}})
        self.corpus.struct(CONTRACTS, "CompiledPlanDocument", [decisions], NON_EXHAUSTIVE)
        self.corpus.export((CONTRACTS, "CompiledPlanDocument"))
        self.assertEqual(self.corpus.problems(), [fails("menura_contracts::Step", "enum")])

    def test_con_6_6a_types_outside_the_surface_are_not_checked(self):
        """rustdoc JSON leaves private fields out; a non-public method and a trait method do not
        name surface types."""
        self.corpus.struct("menura_core", "Internal")
        self.corpus.struct("menura_core", "Formatter")
        hidden = ("model", {"sig": {"output": self.corpus.type_of("menura_core", "Internal")}}, "crate")
        trait_method = ("fmt", {"sig": {"inputs": [["f", self.corpus.type_of("menura_core", "Formatter")]]}}, "default")
        implementations = [self.corpus.implementation("menura_core", [hidden]),
                           self.corpus.implementation("menura_core", [trait_method], trait={"id": 997})]
        self.corpus.struct("menura_core", "Handle", [], NON_EXHAUSTIVE, implementations, private_fields=True)
        self.corpus.export(("menura_core", "Handle"))
        self.assertEqual(self.corpus.problems(), [])

    def test_con_6_6a_a_surface_of_non_exhaustive_types_passes(self):
        self.corpus.enum(CONTRACTS, "Dialect", attributes=["non_exhaustive"])
        dialect = self.corpus.field("menura_core", "dialect", self.corpus.type_of(CONTRACTS, "Dialect"))
        self.corpus.struct("menura_core", "CompileOptions", [dialect], NON_EXHAUSTIVE)
        self.corpus.export(("menura_core", "CompileOptions"), (CONTRACTS, "Dialect"))
        self.assertEqual(self.corpus.problems(), [])


class ToolchainTest(unittest.TestCase):
    """CON-6.6 with T17: rustdoc JSON is built with the nightly pinned by date in the workflow."""

    def test_con_6_6_the_toolchain_is_a_nightly_pinned_by_date(self):
        environment = dict(rust_surface.os.environ)
        try:
            rust_surface.os.environ["COVERAGE_TOOLCHAIN"] = "nightly-2026-12-15"
            self.assertEqual(rust_surface.toolchain(), "nightly-2026-12-15")
            for channel in ("nightly", "stable", "1.97.0", ""):
                rust_surface.os.environ["COVERAGE_TOOLCHAIN"] = channel
                with self.assertRaises(SystemExit):
                    rust_surface.toolchain()
        finally:
            rust_surface.os.environ.clear()
            rust_surface.os.environ.update(environment)


if __name__ == "__main__":
    unittest.main()
