use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};
#[derive(Clone, serde::Serialize)]
pub struct PreviewPage {
    pub html: String,
    pub page: usize,
    pub count: usize,
}
#[derive(Default)]
pub struct Document {
    pub asset_epoch: u64,
    pub assets: Vec<soraepub_core::EpubAsset>,
    pub pending_images: Option<PathBuf>,
    pub pending_assets: Vec<soraepub_core::EpubAsset>,
    pub project: Option<PathBuf>,
    pub pending: Option<PathBuf>,
    pub images: Option<PathBuf>,
    pub preview: Option<PreviewPage>,
    pub detached: Option<(String, usize)>,
}
#[derive(Default)]
pub struct Workspace {
    pub documents: HashMap<String, Document>,
    pub quitting: Option<VecDeque<String>>,
}
impl Workspace {
    pub fn accept(&mut self, label: &str) {
        let doc = self.documents.entry(label.into()).or_default();
        doc.project = doc.pending.take();
        doc.assets = std::mem::take(&mut doc.pending_assets);
        doc.asset_epoch += 1;
        doc.images = doc.pending_images.take();
    }
    pub fn reset(&mut self, label: &str) {
        let doc = self.documents.entry(label.into()).or_default();
        doc.project = None;
        doc.images = None;
        doc.pending_images = None;
        doc.assets.clear();
        doc.asset_epoch += 1;
        doc.pending_assets.clear();
        doc.pending = None;
    }
    pub fn approve(&mut self, label: &str) -> Result<Option<String>, String> {
        let queue = self.quitting.as_mut().ok_or("終了確認中ではありません")?;
        if queue.front().map(String::as_str) != Some(label) {
            return Err("確認する書類が異なります".into());
        }
        queue.pop_front();
        Ok(queue.front().cloned())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_are_per_document_and_pending_is_not_a_save_target() {
        let mut w = Workspace::default();
        w.documents.entry("a".into()).or_default().pending = Some("a.json".into());
        assert!(w.documents["a"].project.is_none());
        w.documents.get_mut("a").unwrap().pending_images = Some("/images/selected".into());
        w.accept("a");
        assert_eq!(w.documents["a"].images, Some("/images/selected".into()));
        assert_eq!(w.documents["a"].project, Some("a.json".into()));
        w.documents.entry("b".into()).or_default().images = Some("images-b".into());
        w.reset("a");
        assert!(w.documents["a"].project.is_none());
        assert_eq!(w.documents["b"].images, Some("images-b".into()));
    }
    #[test]
    fn quit_approval_checks_order_and_cancel_preserves_documents() {
        let mut w = Workspace::default();
        w.documents.entry("a".into()).or_default();
        w.documents.entry("b".into()).or_default();
        w.quitting = Some(["a".into(), "b".into()].into());
        assert!(w.approve("b").is_err());
        assert_eq!(w.approve("a").unwrap(), Some("b".into()));
        w.quitting = None;
        assert_eq!(w.documents.len(), 2);
        assert!(w.approve("b").is_err());
    }
}

#[cfg(test)]
mod quit_completion_tests {
    use super::*;
    #[test]
    fn approval_keeps_documents_until_every_window_is_approved() {
        let mut w = Workspace::default();
        w.documents.entry("a".into()).or_default();
        w.documents.entry("b".into()).or_default();
        w.quitting = Some(["a".into(), "b".into()].into());
        assert_eq!(w.approve("a").unwrap(), Some("b".into()));
        assert_eq!(w.documents.len(), 2);
        assert_eq!(w.approve("b").unwrap(), None);
        assert_eq!(w.documents.len(), 2);
    }
}
