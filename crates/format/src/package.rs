use serde::{Deserialize, Serialize};

use crate::{Map, PackageId, Version};

/// `chara-package.yaml`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Package {
    #[cfg_attr(feature = "schema", schemars(extend("const" = crate::FORMAT)))]
    pub format: u32,
    pub id: PackageId,
    pub version: Version,
    pub license: String,
    pub credits: Vec<Credit>,
    /// Directly referenced packages and the minimum versions required.
    #[serde(default)]
    pub dependencies: Map<PackageId, Version>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
