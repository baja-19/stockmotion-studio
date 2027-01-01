//! Kontrak backend render (PRD multi-backend, MBR-P0-002). Versi ini hanya punya backend lokal.
use crate::engine::{self, Control, Output, Plan, Progress, Settings};
use crate::server::Local;
use std::{path::Path, sync::Arc};

pub trait RenderBackend {
    /// `None` = dijeda; lanjutkan dengan folder kerja yang sama.
    fn render(&self, settings: &Settings, work: &Path, control: &Arc<Control>, progress: &(dyn Fn(Progress) + Sync), cached: Option<Plan>) -> Result<Option<Output>, String>;
}

/// Render di laptop ini dengan mesin Rust yang sudah ada.
pub struct LocalBackend<'a>(pub &'a Local);

impl RenderBackend for LocalBackend<'_> {
    fn render(&self, settings: &Settings, work: &Path, control: &Arc<Control>, progress: &(dyn Fn(Progress) + Sync), cached: Option<Plan>) -> Result<Option<Output>, String> {
        engine::render(self.0, settings, work, control, progress, cached)
    }
}
