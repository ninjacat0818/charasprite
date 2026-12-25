//! JSON Schemas of the types that have their own way of reading and writing.

use std::{borrow::Cow, collections::BTreeMap};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

use crate::{
    AreaIndex, Art, ArtDef, Color, DataId, Frames, GridName, Map, PackageId, Picture, Usable,
    Version,
};

/// One segment of an ID, as in [`crate::is_valid_name`].
pub(crate) const NAME: &str = "^[a-z0-9_-]+$";

/// A name defined by a rig, view or component, such as `stand`. Used only in the schemas.
pub(crate) struct Name;

macro_rules! text {
    ($($type:ident, $pattern:literal, $description:literal;)*) => {$(
        impl JsonSchema for $type {
            fn schema_name() -> Cow<'static, str> {
                stringify!($type).into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "description": $description,
                    "type": "string",
                    "pattern": $pattern,
                })
            }
        }
    )*};
}

text! {
    Name, "^[a-z0-9_-]+$", "Name of lowercase letters, digits, `-` and `_`";
    PackageId, "^@[a-z0-9_-]+/[a-z0-9_-]+$", "ID of a package: `@namespace/package`";
    DataId, "^@[a-z0-9_-]+/[a-z0-9_-]+/[a-z0-9_-]+$", "ID of data in a package: `@namespace/package/name`";
    Usable, "^@[a-z0-9_-]+/[a-z0-9_-]+(/[a-z0-9_-]+)?$", "ID of a component, or of a package for all of its components";
    Version, "^(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)$", "`major.minor.patch`";
    Color, "^#[0-9A-Fa-f]{6}$", "`#RRGGBB`";
    GridName, "^[a-z0-9_-]+(/[a-z0-9_-]+)*$", "Folder of drawings, from the folder next to the file, such as `stand/down`";
    AreaIndex, "^[1-9a-z]$", "Index of an area: `1` to `9`, then `a` to `z`";
}

impl<K: JsonSchema, V: JsonSchema> JsonSchema for Map<K, V> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        BTreeMap::<K, V>::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        BTreeMap::<K, V>::json_schema(generator)
    }
}

impl JsonSchema for Picture {
    fn schema_name() -> Cow<'static, str> {
        "Picture".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "anyOf": [
                {
                    "description": "Draws nothing. In a mask, erases nothing.",
                    "type": "string",
                    "const": "Hidden",
                },
                generator.subschema_for::<Frames>(),
            ],
        })
    }
}

impl JsonSchema for Art {
    fn schema_name() -> Cow<'static, str> {
        "Art".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let def = generator.subschema_for::<ArtDef>();
        json_schema!({
            "description": "Art for one view. A list with `shapes` if the kind has `fits`, and a map without `shapes` otherwise.",
            "anyOf": [
                {
                    "allOf": [def],
                    "not": {"required": ["shapes"]},
                },
                {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "allOf": [def],
                        "required": ["shapes"],
                    },
                },
            ],
        })
    }
}
