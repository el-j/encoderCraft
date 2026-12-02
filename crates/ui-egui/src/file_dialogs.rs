//! Native file dialogs that never block the frame, through craft-libs' craft-dialogs, as the other Craft apps open
//! them.
//!
//! A blocking `rfd` dialog runs inside the frame: the window stops drawing until it closes, and on macOS an event that
//! arrives meanwhile (a file dragged over the window) re-enters winit's handler and aborts the app. Here, whatever needs
//! a path asks for it and returns:
//!
//! - the app's own code calls [`EncoderCraftApp::ask_file`];
//! - a panel, which only holds its own state, calls [`ask`]. The request waits on this thread until the app takes it at
//!   the end of the frame.
//!
//! A dialog asked for on behalf of one row (a job, an output target, a watch folder) goes through
//! [`EncoderCraftApp::ask_file_for`] or [`ask_for`], with that row's identity as its owner.
//!
//! The desktop app shows the next dialog after the frame ([`EncoderCraftApp::show_pending_dialogs`]), and the
//! continuation runs with the chosen paths at the start of a later frame. It gets none after Cancel, or when no dialog
//! could be shown (and the app says why). Asking again for the dialog that is already waiting or showing, from the same
//! code and for the same owner, brings it to the front instead of queuing a second one. Two rows asking for the same
//! dialog from the same code each get their own.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::Location;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

pub use craft_dialogs::{Answer, FileDialog, Override, Request};
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};

use crate::EncoderCraftApp;

/// What runs with the chosen paths: none after Cancel or when no dialog could be shown.
pub type Then = Box<dyn FnOnce(&mut EncoderCraftApp, Vec<PathBuf>)>;

/// Which dialog was asked for, by which code and for what: asking again with all three the same raises the one already
/// asked for.
#[derive(Clone, Debug, PartialEq)]
struct AskKey {
    request: Request,
    origin: &'static Location<'static>,
    owner: Owner,
}

/// The row a dialog's answer is for (a job, an output target, a watch folder), so that the same dialog asked for by the
/// same code for two rows gets one for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owner(Option<u64>);

impl Owner {
    /// No row: a dialog that has only one place in the app.
    pub const NONE: Self = Self(None);

    /// The row named by `key`, such as a job ID and a target ID.
    pub fn of(key: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        Self(Some(hasher.finish()))
    }
}

/// A dialog's continuation.
pub struct Asked {
    key: AskKey,
    then: Then,
}

thread_local! {
    /// Requests from panels, taken by the app at the end of the frame.
    static FROM_PANELS: RefCell<Vec<(AskKey, Then)>> = const { RefCell::new(Vec::new()) };
}

/// Asks for `dialog` from a panel; `then` runs with the chosen paths on a later frame. See the module docs.
#[track_caller]
pub fn ask(dialog: FileDialog, then: impl FnOnce(&mut EncoderCraftApp, Vec<PathBuf>) + 'static) {
    ask_for(Owner::NONE, dialog, then);
}

/// Asks for `dialog` from a panel on behalf of `owner`, the row the answer is for ([`Owner::of`] its job, target or
/// watch folder ID). The same code asking for the same dialog for another owner queues a dialog of its own.
#[track_caller]
pub fn ask_for(owner: Owner, dialog: FileDialog, then: impl FnOnce(&mut EncoderCraftApp, Vec<PathBuf>) + 'static) {
    let key = AskKey { request: Request::File(dialog), origin: Location::caller(), owner };
    FROM_PANELS.with(|asked| asked.borrow_mut().push((key, Box::new(then))));
}

/// The app's dialogs and the requests not yet answered.
pub struct FileDialogs {
    dialogs: craft_dialogs::Dialogs<Asked>,
    asked: Vec<AskKey>,
    /// The egui context to wake when an answer arrives, known from the first frame on.
    repaint: Arc<OnceLock<egui::Context>>,
}

impl Default for FileDialogs {
    fn default() -> Self {
        let repaint: Arc<OnceLock<egui::Context>> = Arc::default();
        let wake = {
            let repaint = Arc::clone(&repaint);
            craft_dialogs::Wake::new(move || {
                if let Some(ctx) = repaint.get() {
                    ctx.request_repaint();
                }
            })
        };
        Self { dialogs: craft_dialogs::Dialogs::new(wake), asked: Vec::new(), repaint }
    }
}

impl FileDialogs {
    /// Answers every request with `answer_with` instead of a native dialog (tests and automation); `None` shows native
    /// dialogs again.
    pub fn set_override(&mut self, answer_with: Option<Override>) {
        self.dialogs.set_override(answer_with);
    }

    /// Requests that have not been answered yet.
    pub fn pending(&self) -> usize {
        self.asked.len()
    }

    fn queue(&mut self, key: AskKey, then: Then) -> bool {
        if self.asked.contains(&key) {
            self.dialogs.raise();
            return false;
        }
        let Request::File(dialog) = key.request.clone() else {
            return false;
        };
        self.asked.push(key.clone());
        self.dialogs.ask(dialog, Asked { key, then });
        true
    }
}

/// A parent for showing dialogs without a window (tests): every handle is unavailable.
pub struct NoWindow;

impl HasWindowHandle for NoWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for NoWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl EncoderCraftApp {
    /// Queues `dialog`; `then` runs with the chosen paths on a later frame. Returns false, and drops `then`, when the
    /// same code already asked for the same dialog and it hasn't answered yet.
    #[track_caller]
    pub(crate) fn ask_file(&mut self, dialog: FileDialog, then: impl FnOnce(&mut EncoderCraftApp, Vec<PathBuf>) + 'static) -> bool {
        self.ask_file_for(Owner::NONE, dialog, then)
    }

    /// [`Self::ask_file`] on behalf of `owner`, the row or the jobs the answer is for: the same dialog from the same code
    /// for another owner is queued on its own.
    #[track_caller]
    pub(crate) fn ask_file_for(&mut self, owner: Owner, dialog: FileDialog, then: impl FnOnce(&mut EncoderCraftApp, Vec<PathBuf>) + 'static) -> bool {
        let key = AskKey { request: Request::File(dialog), origin: Location::caller(), owner };
        self.file_dialogs.queue(key, Box::new(then))
    }

    /// Takes the requests the panels made this frame. Call after the panels have drawn.
    pub(crate) fn take_panel_dialog_requests(&mut self) {
        for (key, then) in FROM_PANELS.with(|asked| std::mem::take(&mut *asked.borrow_mut())) {
            self.file_dialogs.queue(key, then);
        }
    }

    /// Runs the continuations of the dialogs that have answered. Call at the start of a frame, with its context, which
    /// the answers to come will wake.
    pub(crate) fn run_file_dialog_answers(&mut self, ctx: &egui::Context) {
        let _ = self.file_dialogs.repaint.set(ctx.clone());
        for (asked, answer) in self.file_dialogs.dialogs.take_answers() {
            let Asked { key, then } = asked;
            if let Some(index) = self.file_dialogs.asked.iter().position(|asked| *asked == key) {
                self.file_dialogs.asked.remove(index);
            }
            let paths = match answer {
                Answer::Paths(paths) => paths,
                Answer::Saved { path, .. } => vec![path],
                Answer::Unavailable(why) => {
                    self.conversion_status = Some(crate::i18n::fill("The file dialog couldn't be shown: {error}", &[("error", &why)]));
                    Vec::new()
                }
                Answer::Cancelled | Answer::Message(_) => Vec::new(),
            };
            then(self, paths);
        }
    }

    /// Shows the next dialog asked for, owned by `parent`. The desktop app calls this after every frame with its
    /// window; [`NoWindow`] stands in where there is none.
    pub fn show_pending_dialogs<W: HasWindowHandle + HasDisplayHandle>(&mut self, parent: Option<&W>) {
        self.take_panel_dialog_requests();
        self.file_dialogs.dialogs.show_pending(parent);
    }

    /// The app's file dialogs, for a test or automation to answer them with [`FileDialogs::set_override`].
    pub fn file_dialogs_mut(&mut self) -> &mut FileDialogs {
        &mut self.file_dialogs
    }
}

/// The first path chosen, if any.
pub fn first(paths: Vec<PathBuf>) -> Option<PathBuf> {
    paths.into_iter().next()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use encodercraft_engine::QueueManager;
    use encodercraft_presets::PresetRegistry;

    use super::*;

    fn app_answering(answer: Answer) -> EncoderCraftApp {
        let mut app = EncoderCraftApp::new(Arc::new(QueueManager::new_in_memory()), Arc::new(Mutex::new(PresetRegistry::default())));
        app.file_dialogs_mut().set_override(Some(Box::new(move |_| answer.clone())));
        app
    }

    /// Shows what was asked and runs what answered, frame by frame, until nothing waits (at most five seconds).
    fn settle(app: &mut EncoderCraftApp) {
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            app.show_pending_dialogs::<NoWindow>(None);
            app.run_file_dialog_answers(&ctx);
            if app.file_dialogs.pending() == 0 || Instant::now() > deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_panels_request_runs_its_continuation_with_the_answer_on_a_later_frame() {
        let mut app = app_answering(Answer::Paths(vec![PathBuf::from("chosen")]));
        let got = Rc::new(RefCell::new(None));
        let seen = Rc::clone(&got);
        ask(FileDialog::folder(), move |_, paths| *seen.borrow_mut() = Some(paths));
        assert!(got.borrow().is_none(), "nothing runs while the panel draws");
        settle(&mut app);
        assert_eq!(got.borrow().as_deref(), Some(&[PathBuf::from("chosen")][..]));
    }

    #[test]
    fn asking_again_for_the_waiting_dialog_does_not_queue_a_second_one() {
        let mut app = app_answering(Answer::Cancelled);
        for _ in 0..3 {
            app.ask_file(FileDialog::open(), |_, _| {});
        }
        assert_eq!(app.file_dialogs.pending(), 1);
        settle(&mut app);
        assert_eq!(app.file_dialogs.pending(), 0);
    }

    #[test]
    fn the_same_dialog_from_the_same_code_for_two_rows_queues_one_for_each() {
        let mut app = app_answering(Answer::Paths(vec![PathBuf::from("chosen")]));
        let got = Rc::new(RefCell::new(Vec::new()));
        // One call site, as a panel drawing its rows reaches it: the first row asks twice, the second row once.
        for row in ["first row", "second row", "first row"] {
            let seen = Rc::clone(&got);
            ask_for(Owner::of(row), FileDialog::folder().title("Select Output Directory"), move |_, paths| {
                seen.borrow_mut().push((row, paths));
            });
        }
        app.take_panel_dialog_requests();
        assert_eq!(app.file_dialogs.pending(), 2, "the second row keeps its own dialog; the first row's second ask raises its first");
        settle(&mut app);
        let chosen = vec![PathBuf::from("chosen")];
        assert_eq!(*got.borrow(), vec![("first row", chosen.clone()), ("second row", chosen)]);
    }

    #[test]
    fn the_app_asking_the_same_dialog_for_two_owners_queues_one_for_each() {
        let mut app = app_answering(Answer::Cancelled);
        for jobs in [["job-1"], ["job-2"], ["job-1"]] {
            app.ask_file_for(Owner::of(jobs), FileDialog::folder(), |_, _| {});
        }
        assert_eq!(app.file_dialogs.pending(), 2);
        settle(&mut app);
        assert_eq!(app.file_dialogs.pending(), 0);
    }

    #[test]
    fn a_dialog_that_cannot_show_gives_no_paths_and_says_why() {
        let mut app = app_answering(Answer::Unavailable("no portal".into()));
        let got = Rc::new(RefCell::new(None));
        let seen = Rc::clone(&got);
        app.ask_file(FileDialog::save(), move |_, paths| *seen.borrow_mut() = Some(paths));
        settle(&mut app);
        assert_eq!(got.borrow().as_deref(), Some(&[][..]), "the continuation runs, with nothing chosen");
        assert!(app.conversion_status.as_deref().is_some_and(|status| status.contains("no portal")), "{:?}", app.conversion_status);
    }

    #[test]
    fn add_watch_folder_adds_the_folder_the_dialog_answers() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app_answering(Answer::Paths(vec![dir.path().to_path_buf()]));
        let config = tempfile::tempdir().unwrap();
        app.queue_mgr.set_conversion_preferences_path(config.path().join("preferences.json"));
        let before = app.watch_state.configs.len();
        app.run_command(crate::commands::AppCommand::AddWatchFolder);
        assert_eq!(app.watch_state.configs.len(), before, "the command returns before the folder is chosen");
        assert_eq!(app.file_dialogs.pending(), 1, "status: {:?}", app.conversion_status);
        settle(&mut app);
        assert!(
            app.watch_state.configs.iter().any(|config| config.watch_dir == dir.path()),
            "{:?} status {:?}",
            app.watch_state.configs,
            app.conversion_status
        );
    }
}
