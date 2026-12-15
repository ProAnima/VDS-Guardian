use crate::{ConfigurationStoreError, storage};
use guardian_core::{FilesystemCapturePlan, PlanId, ProfileId, SourceLayout};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoredCapturePlan {
    pub plan: FilesystemCapturePlan,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_layout: Option<SourceLayout>,
}

impl StoredCapturePlan {
    pub fn new(plan: FilesystemCapturePlan) -> Result<Self, ConfigurationStoreError> {
        let sha256 = plan
            .canonical_sha256()
            .map_err(|_| ConfigurationStoreError::Invalid)?;
        Ok(Self {
            plan,
            sha256,
            source_layout: None,
        })
    }
    pub fn with_source_layout(
        mut self,
        source_layout: SourceLayout,
    ) -> Result<Self, ConfigurationStoreError> {
        source_layout
            .validate()
            .map_err(|_| ConfigurationStoreError::Invalid)?;
        self.source_layout = Some(source_layout);
        Ok(self)
    }
    pub fn validate(&self) -> Result<(), ConfigurationStoreError> {
        let sha256 = self
            .plan
            .canonical_sha256()
            .map_err(|_| ConfigurationStoreError::Invalid)?;
        (sha256 == self.sha256)
            .then_some(())
            .ok_or(ConfigurationStoreError::Invalid)?;
        if let Some(layout) = &self.source_layout {
            layout
                .validate()
                .map_err(|_| ConfigurationStoreError::Invalid)?;
        }
        Ok(())
    }
}

pub struct CapturePlanStore {
    path: PathBuf,
}

impl CapturePlanStore {
    #[must_use]
    pub fn at(directory: impl AsRef<Path>) -> Self {
        Self {
            path: directory.as_ref().join("plans.json"),
        }
    }
    pub fn list(&self) -> Result<Vec<StoredCapturePlan>, ConfigurationStoreError> {
        let _lock = storage::lock(&self.path)?;
        Ok(self.read()?.plans.into_values().collect())
    }
    pub fn upsert(&self, plan: StoredCapturePlan) -> Result<(), ConfigurationStoreError> {
        plan.validate()?;
        let _lock = storage::lock(&self.path)?;
        let mut document = self.read()?;
        document
            .plans
            .insert(plan.plan.plan_id.as_str().to_owned(), plan);
        storage::write_json(&self.path, &document)
    }
    /// Stores the confirmed selection for its server and repository, replacing any other plan
    /// saved for the same pair: a pair has one current selection, not one plan per run.
    pub fn save_selection(&self, plan: StoredCapturePlan) -> Result<(), ConfigurationStoreError> {
        plan.validate()?;
        let _lock = storage::lock(&self.path)?;
        let mut document = self.read()?;
        let (profile_id, repository_id) = (&plan.plan.profile_id, &plan.plan.repository_id);
        document.plans.retain(|_, stored| {
            stored.plan.profile_id != *profile_id || stored.plan.repository_id != *repository_id
        });
        document
            .plans
            .insert(plan.plan.plan_id.as_str().to_owned(), plan);
        storage::write_json(&self.path, &document)
    }
    /// Removes every plan of a server; returns how many were removed.
    pub fn remove_for_profile(
        &self,
        profile_id: &ProfileId,
    ) -> Result<usize, ConfigurationStoreError> {
        let _lock = storage::lock(&self.path)?;
        let mut document = self.read()?;
        let before = document.plans.len();
        document
            .plans
            .retain(|_, stored| stored.plan.profile_id != *profile_id);
        let removed = before - document.plans.len();
        if removed > 0 {
            storage::write_json(&self.path, &document)?;
        }
        Ok(removed)
    }
    fn read(&self) -> Result<Document, ConfigurationStoreError> {
        let document = storage::read_json(&self.path)?.unwrap_or_else(Document::empty);
        if document.format_version != FORMAT_VERSION {
            return Err(ConfigurationStoreError::Invalid);
        }
        for (id, plan) in &document.plans {
            if PlanId::parse(id).is_err()
                || plan.plan.plan_id.as_str() != id
                || plan.validate().is_err()
            {
                return Err(ConfigurationStoreError::Invalid);
            }
        }
        Ok(document)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    format_version: u32,
    plans: BTreeMap<String, StoredCapturePlan>,
    #[serde(flatten, default)]
    extensions: BTreeMap<String, serde_json::Value>,
}
impl Document {
    fn empty() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            plans: BTreeMap::new(),
            extensions: BTreeMap::new(),
        }
    }
}
