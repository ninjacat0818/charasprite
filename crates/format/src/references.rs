use std::mem;

use crate::{
    Art, CharacterDef, Component, DataId, ExtraArt, Look, Map, Node, PackageId, Shape, Usable, View,
};

/// Types that reference other data. Used to determine the series of the references after reading.
pub trait References {
    /// Passes the package of every referenced ID to `f`.
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId));
}

impl References for DataId {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        f(self.package_mut());
    }
}

impl<T: References> References for Vec<T> {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.iter_mut().for_each(|item| item.each_package(f));
    }
}

/// Rewriting the keys changes their order, so the map is rebuilt.
fn keys<V>(map: &mut Map<DataId, V>, f: &mut dyn FnMut(&mut PackageId)) {
    let entries = mem::take(&mut **map).into_iter();
    *map = entries
        .map(|(mut id, value)| {
            id.each_package(f);
            (id, value)
        })
        .collect();
}

fn values<V: References>(map: &mut Map<String, V>, f: &mut dyn FnMut(&mut PackageId)) {
    map.values_mut().for_each(|value| value.each_package(f));
}

impl References for View {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.rig.each_package(f);
    }
}

impl References for Shape {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.rig.each_package(f);
        keys(&mut self.templates, f);
    }
}

impl References for Component {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.rig.each_package(f);
        self.shapes.each_package(f);
        keys(&mut self.views, f);
        for art in self.views.values_mut() {
            art.each_package(f);
        }
    }
}

impl References for ExtraArt {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.component.each_package(f);
        self.view.each_package(f);
        self.art.each_package(f);
    }
}

impl References for Art {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        let defs = match self {
            Art::Common(def) => std::slice::from_mut(def),
            Art::ByShape(defs) => defs,
        };
        for def in defs {
            def.shapes.each_package(f);
        }
    }
}

impl References for Node {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.component.each_package(f);
        keys(&mut self.arts, f);
        for art in self.arts.values_mut() {
            art.each_package(f);
        }
        values(&mut self.slots, f);
    }
}

impl References for Usable {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        match self {
            Usable::Package(id) => f(id),
            Usable::Component(id) => id.each_package(f),
        }
    }
}

impl References for CharacterDef {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.components.each_package(f);
    }
}

impl References for Look {
    fn each_package(&mut self, f: &mut dyn FnMut(&mut PackageId)) {
        self.root.each_package(f);
    }
}
