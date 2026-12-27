//! Which file to open or save, asked with the system's own dialogs.

use std::path::PathBuf;

use dfui::widgets::{Overlays, Store};
use dfui::{EventCx, Handle};

use crate::doc::Document;
use crate::editor::Editor;

/// The file commands, for buttons and keys.
#[derive(Clone)]
pub struct Files {
    pub store: Store<Editor>,
    pub overlays: Handle<Overlays>,
}

impl Files {
    pub fn new_drawing(&self, cx: &mut EventCx) {
        self.unless_unsaved(cx, |s| s.update(|e| e.show(Document::new(), None)));
    }

    pub fn quit(&self, cx: &mut EventCx) {
        self.unless_unsaved(cx, |_| dfui::quit());
    }

    pub fn open(&self, cx: &mut EventCx) {
        self.unless_unsaved(cx, |s| {
            let before = s.lock().doc.clone();
            pick(
                s,
                drawings(s),
                rfd::FileDialog::pick_file,
                move |e, path| {
                    // The editor stays usable behind the dialog.
                    match e.doc == before {
                        true => e.load(path),
                        false => e.message = "The drawing changed meanwhile: open again".into(),
                    }
                },
            );
        });
    }

    /// Saves to the drawing's file, or asks for one if it has none.
    pub fn save(&self) {
        let path = self.store.lock().path.clone();
        match path {
            Some(path) => self.store.update(|e| e.save_to(path)),
            None => self.save_as(),
        }
    }

    pub fn save_as(&self) {
        let dialog = drawings(&self.store);
        pick(
            &self.store,
            dialog,
            rfd::FileDialog::save_file,
            |e, path| {
                // The dialog asked about replacing the name as it was typed.
                if path.extension().is_some() {
                    return e.save_to(path);
                }
                let path = path.with_extension("json");
                match path.exists() {
                    true => e.message = format!("{} exists: pick it to replace it", path.display()),
                    false => e.save_to(path),
                }
            },
        );
    }

    /// Asks for an image to draw after.
    pub fn refer(&self) {
        let now = self.store.lock().doc.reference.clone();
        let near = now.map(|r| r.path).or(self.store.lock().path.clone());
        let dialog = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]);
        let dialog = beside(dialog, near);
        pick(
            &self.store,
            dialog,
            rfd::FileDialog::pick_file,
            Editor::refer,
        );
    }

    /// Runs `f` at once, or after asking if that loses changes.
    fn unless_unsaved(&self, cx: &mut EventCx, f: impl Fn(&Store<Editor>) + 'static) {
        if !self.store.lock().dirty() {
            return f(&self.store);
        }
        let store = self.store.clone();
        self.overlays.confirm(
            cx,
            "Discard changes?",
            "The drawing has changes that aren't saved.",
            "Discard",
            "Cancel",
            move |_| f(&store),
        );
    }
}

fn drawings(store: &Store<Editor>) -> rfd::FileDialog {
    let path = store.lock().path.clone();
    let name = path.as_deref().and_then(|p| p.file_name());
    let name = name.map_or("layout.json".into(), |n| n.to_string_lossy().into_owned());
    let dialog = rfd::FileDialog::new()
        .add_filter("Drawings", &["json"])
        .set_file_name(name);
    beside(dialog, path)
}

/// Starts `dialog` in the folder of `path`, or in the current one.
fn beside(dialog: rfd::FileDialog, path: Option<PathBuf>) -> rfd::FileDialog {
    let dir = path
        .and_then(|p| std::path::absolute(p).ok())
        .and_then(|p| Some(p.parent()?.to_owned()))
        .or_else(|| std::env::current_dir().ok());
    match dir {
        Some(dir) => dialog.set_directory(dir),
        None => dialog,
    }
}

/// Shows a dialog beside the UI, which goes on, and hands `then` what was
/// picked; one at a time.
fn pick(
    store: &Store<Editor>,
    dialog: rfd::FileDialog,
    ask: fn(rfd::FileDialog) -> Option<PathBuf>,
    then: impl FnOnce(&mut Editor, PathBuf) + Send + 'static,
) {
    let mut e = store.lock();
    if std::mem::replace(&mut e.picking, true) {
        return;
    }
    drop(e);
    let store = store.clone();
    std::thread::spawn(move || {
        let picked = ask(dialog);
        store.update(|e| {
            e.picking = false;
            if let Some(path) = picked {
                then(e, path);
            }
        });
    });
}
