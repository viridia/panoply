use bevy::{asset::LoadContext, log::warn, reflect::TypeRegistry};
use panoply_saga::{scripted::AspectDecl, FormulaQueue};
use serde::{
    de::{self, DeserializeSeed, Visitor},
    Deserializer,
};
use std::{fmt, sync::Arc};

/// A list of aspects.
pub type AspectList = Vec<Arc<dyn Aspect>>;

use super::{aspect::Aspect, AspectDeserializer, ScriptedAspect};

/// What reading an asset's aspects takes. A `&mut` to it reads an aspect map as an
/// [`AspectList`]; the seeds for what holds one, an exemplar or a precinct's instance, wrap that
/// `&mut` and pass it down.
pub struct AspectReader<'a, 'b> {
    /// The native aspects' types.
    pub type_registry: &'a TypeRegistry,

    /// The asset being loaded, which the aspects' dependencies become dependencies of.
    pub load_context: &'a mut LoadContext<'b>,

    /// Collects the aspects' formulas, for the loader to compile.
    pub formulas: &'a mut FormulaQueue,

    /// The scripted aspects the asset may hold, from the modules its file names. One it holds
    /// that is not among them is skipped.
    pub scripted: &'a [Arc<AspectDecl>],
}

impl<'de> DeserializeSeed<'de> for &mut AspectReader<'_, '_> {
    type Value = AspectList;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<AspectList, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for &mut AspectReader<'_, '_> {
    type Value = AspectList;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an aspect map")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut result: AspectList = Vec::with_capacity(map.size_hint().unwrap_or(0));
        while let Some(key) = map.next_key::<String>()? {
            // A scripted aspect's key names its module, which `::` sets apart from a type name.
            if key.contains("::") {
                let value: serde_json::Value = map.next_value()?;
                let path = self.load_context.path().to_string();
                let Some(decl) = self.scripted.iter().find(|decl| *decl.key == *key) else {
                    warn!("Skipping scripted aspect {key} in {path}: its module did not load");
                    continue;
                };
                match ScriptedAspect::from_json(decl, &value, self.type_registry, &path) {
                    Ok(aspect) => result.push(Arc::new(aspect)),
                    Err(err) => warn!("Skipping scripted aspect {key}: {err}"),
                }
                continue;
            }
            // An aspect type no plugin has registered is skipped rather than failing the whole
            // asset, so modules can be restored one at a time. Saving the asset drops it.
            let Some(type_registration) = self.type_registry.get_with_short_type_path(&key) else {
                warn!(
                    "Skipping unknown aspect type {key} in {}",
                    self.load_context.path()
                );
                map.next_value::<de::IgnoredAny>()?;
                continue;
            };
            let mut aspect = map.next_value_seed(AspectDeserializer {
                type_registration,
                type_registry: self.type_registry,
                formulas: self.formulas,
            })?;
            aspect.load_dependencies(self.load_context);
            result.push(Arc::from(aspect));
        }
        Ok(result)
    }
}
