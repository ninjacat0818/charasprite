use serde::{Deserialize, Serialize};

use crate::{Map, PackageId, Version};

/// `package.ron`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub format: u32,
    pub id: PackageId,
    pub version: Version,
    pub license: String,
    pub credits: Vec<Credit>,
    /// 直接参照するパッケージと、必要な最低の版。
    #[serde(default)]
    pub requires: Map<PackageId, Version>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
