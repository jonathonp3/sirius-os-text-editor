use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4 as gtk;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use sourceview5 as gsv;
use sourceview5::prelude::*;

thread_local! {
    static CURRENT_EDITOR: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) };
}

fn main() -> gtk::glib::ExitCode {
    if std::env::args().any(|argument| argument == "--version") {
        println!("sagitta {}", env!("CARGO_PKG_VERSION"));
        return gtk::glib::ExitCode::SUCCESS;
    }

    let application = adw::Application::builder()
        .application_id("org.siriusos.Sagitta")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    application.connect_activate(|application| {
        activate(application);
    });
    application.connect_open(|application, files, _| {
        let editor = ensure_editor(application);
        if let Some(path) = files.iter().filter_map(|file| file.path()).next() {
            editor.open_path(&path);
        }
        editor.window.present();
    });

    application.run()
}

fn activate(application: &adw::Application) {
    let editor = ensure_editor(application);
    editor.window.present();
}

fn ensure_editor(application: &adw::Application) -> Rc<Editor> {
    if let Some(editor) = CURRENT_EDITOR.with(|slot| slot.borrow().clone()) {
        return editor;
    }

    let editor = build_editor(application);
    CURRENT_EDITOR.with(|slot| *slot.borrow_mut() = Some(editor.clone()));
    editor
}

fn build_editor(application: &adw::Application) -> Rc<Editor> {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Sagitta")
        .default_width(1100)
        .default_height(760)
        .build();

    let header = adw::HeaderBar::new();
    let title = gtk::Label::new(Some("Untitled — Sagitta"));
    title.add_css_class("title");
    header.set_title_widget(Some(&title));

    let new_button = gtk::Button::from_icon_name("document-new-symbolic");
    new_button.set_tooltip_text(Some("New document"));
    let open_button = gtk::Button::from_icon_name("document-open-symbolic");
    open_button.set_tooltip_text(Some("Open"));
    let save_button = gtk::Button::from_icon_name("document-save-symbolic");
    save_button.set_tooltip_text(Some("Save"));

    header.pack_start(&new_button);
    header.pack_start(&open_button);
    header.pack_end(&save_button);

    let buffer = gsv::Buffer::new(None);
    buffer.set_highlight_syntax(true);
    buffer.set_highlight_matching_brackets(true);
    if let Some(scheme) = gsv::StyleSchemeManager::default().scheme("Adwaita") {
        buffer.set_style_scheme(Some(&scheme));
    }

    let view = gsv::View::new();
    view.set_buffer(Some(&buffer));
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_tab_width(4);
    view.set_auto_indent(true);
    view.set_insert_spaces_instead_of_tabs(true);
    view.set_highlight_current_line(true);
    view.set_show_line_numbers(true);
    view.set_hexpand(true);
    view.set_vexpand(true);

    let spell_checker = libspelling::Checker::default();
    if spell_checker.language().is_none() {
        let provider = libspelling::Provider::default();
        for code in ["en_AU", "en_GB", "en_US", "en"] {
            if provider.supports_language(code) {
                spell_checker.set_language(code);
                break;
            }
        }
    }
    let spell_adapter = libspelling::TextBufferAdapter::new(&buffer, &spell_checker);
    spell_adapter.set_enabled(spell_checker.language().is_some());
    spell_adapter.invalidate_all();
    view.set_extra_menu(Some(&spell_adapter.menu_model()));
    view.insert_action_group("spelling", Some(&spell_adapter));

    let scrolled = gtk::ScrolledWindow::builder()
        .child(&view)
        .hexpand(true)
        .vexpand(true)
        .build();

    let status = gtk::Label::new(Some("Ready"));
    status.set_xalign(0.0);
    status.set_margin_top(4);
    status.set_margin_bottom(6);
    status.set_margin_start(12);
    status.set_margin_end(12);
    status.add_css_class("dim-label");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&scrolled);
    content.append(&status);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&content));
    window.set_content(Some(&toolbar));

    let editor = Rc::new(Editor {
        window: window.clone(),
        title,
        buffer,
        status,
        path: RefCell::new(None),
        _spell_checker: spell_checker,
        _spell_adapter: spell_adapter,
    });

    let modified_editor = editor.clone();
    editor
        .buffer
        .connect_modified_changed(move |_| modified_editor.update_title());

    let new_editor = editor.clone();
    new_button.connect_clicked(move |_| new_editor.new_document());
    let open_editor = editor.clone();
    open_button.connect_clicked(move |_| open_editor.open_dialog());
    let save_editor = editor.clone();
    save_button.connect_clicked(move |_| save_editor.save());

    add_window_action(
        application,
        &window,
        "new",
        &["<Control>n"],
        {
            let editor = editor.clone();
            move || editor.new_document()
        },
    );
    add_window_action(
        application,
        &window,
        "open",
        &["<Control>o"],
        {
            let editor = editor.clone();
            move || editor.open_dialog()
        },
    );
    add_window_action(
        application,
        &window,
        "save",
        &["<Control>s"],
        {
            let editor = editor.clone();
            move || editor.save()
        },
    );
    add_window_action(
        application,
        &window,
        "quit",
        &["<Control>q"],
        {
            let window = window.clone();
            move || window.close()
        },
    );

    editor
}

fn add_window_action(
    application: &adw::Application,
    window: &adw::ApplicationWindow,
    name: &str,
    accels: &[&str],
    callback: impl Fn() + 'static,
) {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| callback());
    window.add_action(&action);
    application.set_accels_for_action(&format!("win.{name}"), accels);
}

struct Editor {
    window: adw::ApplicationWindow,
    title: gtk::Label,
    buffer: gsv::Buffer,
    status: gtk::Label,
    path: RefCell<Option<PathBuf>>,
    _spell_checker: libspelling::Checker,
    _spell_adapter: libspelling::TextBufferAdapter,
}

impl Editor {
    fn update_title(&self) {
        let name = self
            .path
            .borrow()
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string());
        let marker = if self.buffer.is_modified() { "*" } else { "" };
        let title = format!("{name}{marker} — Sagitta");
        self.title.set_text(&title);
        self.window.set_title(Some(&title));
    }

    fn set_language(&self, path: &Path) {
        let filename = path.to_string_lossy();
        let language = gsv::LanguageManager::default()
            .guess_language(Some(filename.as_ref()), None);
        self.buffer.set_language(language.as_ref());
    }

    fn new_document(&self) {
        self.buffer.set_text("");
        self.buffer.set_language(None);
        *self.path.borrow_mut() = None;
        self.buffer.set_modified(false);
        self.status.set_text("New document");
        self.update_title();
    }

    fn open_dialog(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Open document");
        dialog.set_modal(true);
        if let Some(path) = self.path.borrow().as_ref().and_then(|path| path.parent()) {
            dialog.set_initial_folder(Some(&gio::File::for_path(path)));
        }
        let editor = self.clone();
        dialog.open(
            Some(&self.window),
            gio::Cancellable::NONE,
            move |result| {
                let Ok(file) = result else {
                    return;
                };
                let Some(path) = file.path() else {
                    return;
                };
                editor.open_path(&path);
            },
        );
    }

    fn open_path(&self, path: &Path) {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                self.buffer.set_text(&text);
                self.set_language(path);
                *self.path.borrow_mut() = Some(path.to_path_buf());
                self.buffer.set_modified(false);
                self.status.set_text(&path.display().to_string());
                self.update_title();
            }
            Err(error) => {
                self.show_error(
                    "Could not open file",
                    &format!("{}: {error}", path.display()),
                );
            }
        }
    }

    fn save(self: &Rc<Self>) {
        let existing = self.path.borrow().clone();
        if let Some(path) = existing {
            self.write_to(&path);
        } else {
            self.save_dialog();
        }
    }

    fn save_dialog(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Save document");
        dialog.set_modal(true);
        dialog.set_initial_name(Some("Untitled.txt"));
        let editor = self.clone();
        dialog.save(
            Some(&self.window),
            gio::Cancellable::NONE,
            move |result| {
                let Ok(file) = result else {
                    return;
                };
                let Some(path) = file.path() else {
                    return;
                };
                editor.write_to(&path);
            },
        );
    }

    fn write_to(&self, path: &Path) {
        let start = self.buffer.start_iter();
        let end = self.buffer.end_iter();
        let text = self.buffer.text(&start, &end, true);
        match std::fs::write(path, text.as_str()) {
            Ok(()) => {
                *self.path.borrow_mut() = Some(path.to_path_buf());
                self.set_language(path);
                self.buffer.set_modified(false);
                self.status.set_text(&format!("Saved {}", path.display()));
                self.update_title();
            }
            Err(error) => {
                self.show_error(
                    "Could not save file",
                    &format!("{}: {error}", path.display()),
                );
            }
        }
    }

    fn show_error(&self, heading: &str, message: &str) {
        let dialog = adw::AlertDialog::builder()
            .heading(heading)
            .body(message)
            .build();
        dialog.add_response("close", "Close");
        dialog.set_default_response(Some("close"));
        dialog.set_close_response("close");
        dialog.present(Some(&self.window));
    }
}
