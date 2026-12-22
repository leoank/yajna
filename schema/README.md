# Schemas, version 1

One JSON Schema (draft 2020-12) per page type, validating the YAML frontmatter of the
corresponding page. `step.json` validates the attribute block on a protocol step. All
schemas allow unknown fields so that a page can carry extra metadata before the schema
catches up; known fields are typed.

`schema_version` is `1` everywhere. A field is added without a bump, since an unknown field is
accepted; a value or a form that is replaced keeps being read, and a command moves pages to the new
one when their owner asks (`yajna migrate-ids`, `yajna migrate-lines`).

The JSON files are the source and are edited by hand. The registry of page types is `ENTITIES` in
`tools/yajna/src/vault.rs`; tests hold the IDs here and the values the templates' comments list to it.
