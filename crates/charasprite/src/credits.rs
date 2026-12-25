use std::{collections::BTreeSet, fmt};

use charasprite_format::{Credit, DataId};

use crate::{Character, Library, RenderError};

/// Credit for one asset that was used.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CreditEntry {
    pub id: DataId,
    pub license: String,
    pub credits: Vec<Credit>,
}

impl fmt::Display for CreditEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} ({})", self.id, self.license)?;
        for credit in &self.credits {
            write!(f, "  {}", credit.name)?;
            if let Some(note) = &credit.note {
                write!(f, " [{note}]")?;
            }
            if let Some(url) = &credit.url {
                write!(f, " <{url}>")?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

impl Character {
    /// Credits for the assets used in the art of the view.
    pub fn credits(&self, view: &DataId) -> Result<Vec<CreditEntry>, RenderError> {
        let scene = self.drawable(view)?;
        let library = self.library();
        let mut entries = BTreeSet::new();
        for placed in &scene.placed {
            let (id, license, credits) = match placed.extra {
                Some(id) => match library.extra_art(id) {
                    Some(extra) => (id, &extra.license, &extra.credits),
                    None => continue,
                },
                None => {
                    let component = placed.component;
                    (
                        &placed.node.component,
                        &component.license,
                        &component.credits,
                    )
                }
            };
            entries.extend(entry(library, id, license.as_deref(), credits));
            if let Some(id) = placed.matched {
                entries.extend(entry(library, id, None, &[]));
            }
        }
        Ok(entries.into_iter().collect())
    }
}

fn entry(
    library: &Library,
    id: &DataId,
    license: Option<&str>,
    extra: &[Credit],
) -> Option<CreditEntry> {
    let manifest = &library.package(id.package())?.manifest;
    Some(CreditEntry {
        id: id.clone(),
        license: license.unwrap_or(&manifest.license).to_owned(),
        credits: manifest.credits.iter().chain(extra).cloned().collect(),
    })
}
