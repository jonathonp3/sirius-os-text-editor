mod agent;
mod clipboard;
mod recent;
mod session;
mod settings;
mod themes;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use gtk4 as gtk;
use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use sourceview5 as gsv;
use sourceview5::prelude::*;

use crate::session::{Session, SessionDocument};
use crate::settings::Settings;

const APP_ID: &str = "org.siriusos.Sagitta";
const APP_ICON_NAME: &str = APP_ID;
const ABOUT_LOGO_PNG: &[u8] = include_bytes!("../packaging/org.siriusos.Sagitta.png");

const TEXT_MIME_TYPES: &[&str] = &[
    "text/plain",
    "text/markdown",
    "text/x-rust",
    "text/x-csrc",
    "text/x-chdr",
    "text/x-python",
    "application/json",
    "application/xml",
    "text/xml",
    "text/html",
    "text/css",
    "text/javascript",
    "application/x-shellscript",
];

thread_local! {
    static CURRENT_EDITOR: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) };
    static THEME_WATCHERS_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

struct BundledTheme {
    name: &'static str,
    light: Option<&'static str>,
    dark: &'static str,
}

const BUNDLED_THEMES: &[BundledTheme] = &[
    BundledTheme {
        name: "Sweet",
        light: Some(include_str!("../themes/libadwaita/Sweet/light.css")),
        dark: include_str!("../themes/libadwaita/Sweet/dark.css"),
    },
    BundledTheme {
        name: "Sweet-Ambar",
        light: Some(include_str!("../themes/libadwaita/Sweet-Ambar/light.css")),
        dark: include_str!("../themes/libadwaita/Sweet-Ambar/dark.css"),
    },
    BundledTheme {
        name: "Sweet-Ambar-Blue",
        light: Some(include_str!(
            "../themes/libadwaita/Sweet-Ambar-Blue/light.css"
        )),
        dark: include_str!("../themes/libadwaita/Sweet-Ambar-Blue/dark.css"),
    },
    BundledTheme {
        name: "Sweet-Ambar-Blue-Dark",
        light: None,
        dark: include_str!("../themes/libadwaita/Sweet-Ambar-Blue-Dark/dark.css"),
    },
    BundledTheme {
        name: "Sweet-Dark",
        light: None,
        dark: include_str!("../themes/libadwaita/Sweet-Dark/dark.css"),
    },
    BundledTheme {
        name: "Sweet-mars",
        light: None,
        dark: include_str!("../themes/libadwaita/Sweet-mars/dark.css"),
    },
    BundledTheme {
        name: "Space-dark",
        light: Some(include_str!("../themes/libadwaita/Space-dark/light.css")),
        dark: include_str!("../themes/libadwaita/Space-dark/dark.css"),
    },
];

fn theme_overlay_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        gtk::glib::user_data_dir().join("themes"),
        gtk::glib::home_dir().join(".themes"),
    ];
    dirs.extend(
        gtk::glib::system_data_dirs()
            .into_iter()
            .map(|directory| directory.join("themes")),
    );
    dirs
}

fn safe_theme_name(theme_name: &str) -> bool {
    !theme_name.is_empty() && theme_name != "." && theme_name != ".." && !theme_name.contains('/')
}

fn find_theme_directory_overlay_in(
    theme_dirs: &[PathBuf],
    theme_name: &str,
    dark: bool,
) -> Option<PathBuf> {
    if !safe_theme_name(theme_name) {
        return None;
    }
    let preferred = if dark { "dark.css" } else { "light.css" };
    let fallback = if dark { "light.css" } else { "dark.css" };
    for theme_root in theme_dirs {
        let overlay_dir = theme_root.join(theme_name).join("libadwaita");
        for filename in [preferred, fallback] {
            let path = overlay_dir.join(filename);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn bundled_theme(theme_name: &str, dark: bool) -> Option<&'static str> {
    let theme = BUNDLED_THEMES
        .iter()
        .find(|theme| theme.name == theme_name)?;
    if dark {
        Some(theme.dark)
    } else if let Some(light) = theme.light {
        Some(light)
    } else {
        Some(theme.dark)
    }
}

fn system_theme_overlay(theme_name: &str, dark: bool) -> Option<String> {
    if let Some(path) = find_theme_directory_overlay_in(&theme_overlay_dirs(), theme_name, dark) {
        if let Ok(css) = std::fs::read_to_string(path) {
            return Some(css);
        }
    }
    bundled_theme(theme_name, dark).map(str::to_string)
}

fn install_theme_watchers(editor: &Rc<Editor>) {
    if THEME_WATCHERS_INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let weak = Rc::downgrade(editor);
    editor
        .interface_settings
        .connect_changed(Some("gtk-theme"), move |_, _| {
            if let Some(editor) = weak.upgrade() {
                if editor.settings.borrow().theme == "system" {
                    editor.apply_settings();
                }
            }
        });
    let weak = Rc::downgrade(editor);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        if let Some(editor) = weak.upgrade() {
            if editor.settings.borrow().theme == "system" {
                editor.apply_settings();
            }
        }
    });
}

fn main() -> gtk::glib::ExitCode {
    if std::env::args().skip(1).any(|argument| argument == "--mcp") {
        return agent::run_mcp();
    }
    if std::env::args().any(|argument| argument == "--version") {
        println!("sagitta {}", env!("CARGO_PKG_VERSION"));
        return gtk::glib::ExitCode::SUCCESS;
    }

    let mut flags = gio::ApplicationFlags::HANDLES_COMMAND_LINE;
    #[cfg(debug_assertions)]
    if std::env::var_os("SAGITTA_AGENT_TEST_INSTANCE").is_some() {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let application = adw::Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();
    application.connect_shutdown(|_| agent::shutdown());
    application.add_main_option(
        "line",
        gtk::glib::Char::from(0),
        gtk::glib::OptionFlags::NONE,
        gtk::glib::OptionArg::Int,
        "Open at a 1-based line number",
        Some("LINE"),
    );
    application.add_main_option(
        "search",
        gtk::glib::Char::from(0),
        gtk::glib::OptionFlags::NONE,
        gtk::glib::OptionArg::String,
        "Search text to reveal",
        Some("TEXT"),
    );
    application.add_main_option(
        "case-sensitive",
        gtk::glib::Char::from(0),
        gtk::glib::OptionFlags::NONE,
        gtk::glib::OptionArg::None,
        "Use case-sensitive search with --search",
        None,
    );
    application.add_main_option(
        "regex",
        gtk::glib::Char::from(0),
        gtk::glib::OptionFlags::NONE,
        gtk::glib::OptionArg::None,
        "Treat --search as a regular expression",
        None,
    );

    application.connect_command_line(|application, command_line| {
        let options = command_line.options_dict();
        let line = options
            .lookup::<i32>("line")
            .ok()
            .flatten()
            .filter(|line| *line > 0)
            .map(|line| line as u32);
        let search = options
            .lookup::<String>("search")
            .ok()
            .flatten()
            .filter(|text| !text.is_empty());
        let case_sensitive = options
            .lookup::<bool>("case-sensitive")
            .ok()
            .flatten()
            .unwrap_or(false);
        let regex = options
            .lookup::<bool>("regex")
            .ok()
            .flatten()
            .unwrap_or(false);
        let editor = ensure_editor(application);
        let arguments = command_line.arguments();
        let mut skip_next = false;
        for argument in arguments.iter().skip(1) {
            if skip_next {
                skip_next = false;
                continue;
            }
            let text = argument.to_string_lossy();
            if !command_line_path_argument(&text) {
                continue;
            }
            if text == "--" {
                continue;
            }
            if text == "--line" || text == "--search" {
                skip_next = true;
                continue;
            }
            if text.starts_with("--line=")
                || text.starts_with("--search=")
                || text == "--case-sensitive"
                || text == "--regex"
            {
                continue;
            }
            if let Some(path) = command_line.create_file_for_arg(argument).path() {
                editor.open_path_at(&path, line, search.as_deref(), case_sensitive, regex);
            }
        }
        editor.window.present();
        gtk::glib::ExitCode::SUCCESS
    });

    application.run()
}

fn ensure_editor(application: &adw::Application) -> Rc<Editor> {
    if let Some(editor) = CURRENT_EDITOR.with(|slot| slot.borrow().clone()) {
        return editor;
    }

    let editor = Editor::new(application);
    CURRENT_EDITOR.with(|slot| *slot.borrow_mut() = Some(editor.clone()));
    install_theme_watchers(&editor);
    if let Err(error) = agent::start() {
        eprintln!("sagitta: agent socket unavailable: {error}");
    }
    editor
}

struct Document {
    id: u64,
    path: RefCell<Option<PathBuf>>,
    buffer: gsv::Buffer,
    view: gsv::View,
    map: gsv::Map,
    tab_page: adw::TabPage,
    search_context: RefCell<Option<gsv::SearchContext>>,
    spell_checker: libspelling::Checker,
    spell_adapter: libspelling::TextBufferAdapter,
    last_seen_mtime: RefCell<Option<SystemTime>>,
    reload_prompt_open: Cell<bool>,
}

struct Editor {
    window: adw::ApplicationWindow,
    header_title: gtk::Label,
    tab_view: adw::TabView,
    status: gtk::Label,
    documents: RefCell<Vec<Rc<Document>>>,
    next_document_id: Cell<u64>,
    settings: RefCell<Settings>,
    interface_settings: gio::Settings,
    settings_window: RefCell<Option<adw::Window>>,
    theme_manager: gsv::StyleSchemeManager,
    css_provider: gtk::CssProvider,
    search_settings: gsv::SearchSettings,
    case_button: gtk::CheckButton,
    regex_button: gtk::CheckButton,
    find_revealer: gtk::Revealer,
    find_entry: gtk::SearchEntry,
    replace_entry: gtk::Entry,
    replace_row: gtk::Box,
    find_status: gtk::Label,
    recent_popover: gtk::Popover,
    recent_search: gtk::SearchEntry,
    recent_list: gtk::ListBox,
    recent_stack: gtk::Stack,
    recent_rows: RefCell<Vec<(gtk::ListBoxRow, PathBuf)>>,
}

impl Editor {
    fn new(application: &adw::Application) -> Rc<Self> {
        let settings = Settings::load();

        let window = adw::ApplicationWindow::builder()
            .application(application)
            .title("Sagitta")
            .default_width(1100)
            .default_height(760)
            .build();

        let header = adw::HeaderBar::new();
        let header_title = gtk::Label::new(Some("Untitled — Sagitta"));
        header_title.add_css_class("title");
        header.set_title_widget(Some(&header_title));

        let new_button = gtk::Button::from_icon_name("document-new-symbolic");
        new_button.set_tooltip_text(Some("New document"));
        let open_button = gtk::MenuButton::new();
        open_button.set_icon_name("document-open-symbolic");
        open_button.set_tooltip_text(Some("Recently Used Documents"));
        let save_button = gtk::Button::from_icon_name("document-save-symbolic");
        save_button.set_tooltip_text(Some("Save"));
        header.pack_start(&new_button);
        header.pack_start(&open_button);
        header.pack_end(&save_button);

        let menu = gio::Menu::new();
        menu.append(Some("Save As…"), Some("win.save-as"));
        menu.append(Some("Print…"), Some("win.print"));
        menu.append(Some("Find"), Some("win.find"));
        menu.append(Some("Replace"), Some("win.replace"));
        menu.append(Some("Settings"), Some("win.settings"));
        menu.append(Some("About Sagitta"), Some("win.about"));
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_tooltip_text(Some("Menu"));
        menu_button.set_menu_model(Some(&menu));
        header.pack_end(&menu_button);

        let search_settings = gsv::SearchSettings::new();
        search_settings.set_wrap_around(true);
        let find_revealer = gtk::Revealer::new();
        find_revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        find_revealer.set_reveal_child(false);

        let find_entry = gtk::SearchEntry::new();
        find_entry.set_placeholder_text(Some("Find"));
        find_entry.set_hexpand(true);
        let case_button = gtk::CheckButton::with_label("Match case");
        let regex_button = gtk::CheckButton::with_label("Regular expression");
        let previous_button = gtk::Button::from_icon_name("go-up-symbolic");
        previous_button.set_tooltip_text(Some("Previous match"));
        let next_button = gtk::Button::from_icon_name("go-down-symbolic");
        next_button.set_tooltip_text(Some("Next match"));
        let find_status = gtk::Label::new(None);
        find_status.add_css_class("dim-label");
        let close_find_button = gtk::Button::from_icon_name("window-close-symbolic");
        close_find_button.set_tooltip_text(Some("Close find bar"));

        let find_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        find_row.set_margin_top(6);
        find_row.set_margin_bottom(4);
        find_row.set_margin_start(10);
        find_row.set_margin_end(10);
        find_row.append(&find_entry);
        find_row.append(&previous_button);
        find_row.append(&next_button);
        let search_options_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        search_options_box.set_margin_top(10);
        search_options_box.set_margin_bottom(10);
        search_options_box.set_margin_start(10);
        search_options_box.set_margin_end(10);
        search_options_box.append(&case_button);
        search_options_box.append(&regex_button);
        let search_options_popover = gtk::Popover::new();
        search_options_popover.set_child(Some(&search_options_box));
        let search_options_button = gtk::MenuButton::new();
        search_options_button.set_icon_name("emblem-system-symbolic");
        search_options_button.set_tooltip_text(Some("Search options"));
        search_options_button.set_direction(gtk::ArrowType::Up);
        search_options_button.set_popover(Some(&search_options_popover));
        search_options_button.add_css_class("flat");
        find_row.append(&search_options_button);
        find_row.append(&find_status);
        find_row.append(&close_find_button);

        let replace_entry = gtk::Entry::new();
        replace_entry.set_placeholder_text(Some("Replace with…"));
        replace_entry.set_hexpand(true);
        let replace_button = gtk::Button::with_label("Replace");
        let replace_all_button = gtk::Button::with_label("Replace all");
        let replace_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        replace_row.set_margin_bottom(8);
        replace_row.set_margin_start(10);
        replace_row.set_margin_end(10);
        replace_row.append(&replace_entry);
        replace_row.append(&replace_button);
        replace_row.append(&replace_all_button);
        replace_row.set_visible(false);

        let find_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        find_content.add_css_class("sagitta-searchbar");
        find_content.append(&find_row);
        find_content.append(&replace_row);
        find_revealer.set_child(Some(&find_content));

        let tab_view = adw::TabView::new();
        tab_view.set_hexpand(true);
        tab_view.set_vexpand(true);
        let tab_bar = adw::TabBar::new();
        tab_bar.set_view(Some(&tab_view));

        let status = gtk::Label::new(Some("Ready"));
        status.set_xalign(0.0);
        status.set_margin_top(4);
        status.set_margin_bottom(6);
        status.set_margin_start(12);
        status.set_margin_end(12);
        status.add_css_class("dim-label");
        status.add_css_class("sagitta-statusbar");

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_top_bar(&tab_bar);
        toolbar.add_bottom_bar(&find_revealer);
        toolbar.add_bottom_bar(&status);
        toolbar.set_content(Some(&tab_view));
        window.set_content(Some(&toolbar));

        let recent = build_recent_popover();
        open_button.set_popover(Some(&recent.popover));

        let css_provider = gtk::CssProvider::new();
        let theme_manager = themes::manager();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &css_provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let editor = Rc::new(Self {
            window: window.clone(),
            header_title,
            tab_view,
            status,
            documents: RefCell::new(Vec::new()),
            next_document_id: Cell::new(1),
            settings: RefCell::new(settings),
            interface_settings: gio::Settings::new("org.gnome.desktop.interface"),
            settings_window: RefCell::new(None),
            theme_manager,
            css_provider,
            search_settings,
            case_button,
            regex_button,
            find_revealer,
            find_entry,
            replace_entry,
            replace_row,
            find_status,
            recent_popover: recent.popover.clone(),
            recent_search: recent.search.clone(),
            recent_list: recent.list.clone(),
            recent_stack: recent.stack.clone(),
            recent_rows: RefCell::new(Vec::new()),
        });

        let weak = Rc::downgrade(&editor);
        new_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.new_document();
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.recent_search.connect_search_changed(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.refresh_recent_documents();
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.recent_search.connect_activate(move |_| {
            if let Some(editor) = weak.upgrade() {
                let path = editor
                    .recent_rows
                    .borrow()
                    .first()
                    .map(|(_, path)| path.clone());
                if let Some(path) = path {
                    editor.open_recent_document(&path);
                }
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.recent_list.connect_row_activated(move |_, row| {
            if let Some(editor) = weak.upgrade() {
                let path = editor
                    .recent_rows
                    .borrow()
                    .iter()
                    .find(|(candidate, _)| candidate == row)
                    .map(|(_, path)| path.clone());
                if let Some(path) = path {
                    editor.open_recent_document(&path);
                }
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.recent_popover.connect_show(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.recent_search.set_text("");
                editor.refresh_recent_documents();
                editor.recent_search.grab_focus();
            }
        });
        let weak = Rc::downgrade(&editor);
        recent.open_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.recent_popover.set_visible(false);
                editor.open_dialog();
            }
        });
        let weak = Rc::downgrade(&editor);
        save_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.save_current();
            }
        });

        let weak = Rc::downgrade(&editor);
        editor.tab_view.connect_selected_page_notify(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.refresh_current();
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.tab_view.connect_close_page(move |view, page| {
            if let Some(editor) = weak.upgrade() {
                editor.handle_tab_close(view, page)
            } else {
                gtk::glib::Propagation::Stop
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.tab_view.connect_page_reordered(move |_, _, _| {
            if let Some(editor) = weak.upgrade() {
                editor.sync_tab_order();
            }
        });

        let weak = Rc::downgrade(&editor);
        editor.find_entry.connect_search_changed(move |entry| {
            if let Some(editor) = weak.upgrade() {
                let query = entry.text();
                editor.search_settings.set_search_text(Some(query.as_str()));
                if query.is_empty() {
                    editor.find_status.set_text("");
                } else {
                    editor.find_next(false);
                }
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.find_entry.connect_activate(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.find_next(false);
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.find_entry.connect_stop_search(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.hide_find();
            }
        });

        let weak = Rc::downgrade(&editor);
        editor.case_button.connect_toggled(move |button| {
            if let Some(editor) = weak.upgrade() {
                editor
                    .search_settings
                    .set_case_sensitive(button.is_active());
                editor.find_next(false);
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.regex_button.connect_toggled(move |button| {
            if let Some(editor) = weak.upgrade() {
                editor.search_settings.set_regex_enabled(button.is_active());
                editor.find_next(false);
            }
        });
        let weak = Rc::downgrade(&editor);
        previous_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.find_next(true);
            }
        });
        let weak = Rc::downgrade(&editor);
        next_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.find_next(false);
            }
        });
        let weak = Rc::downgrade(&editor);
        close_find_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.hide_find();
            }
        });
        let weak = Rc::downgrade(&editor);
        replace_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.replace_next();
            }
        });
        let weak = Rc::downgrade(&editor);
        replace_all_button.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.replace_all();
            }
        });

        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "new",
            &["<Control>n", "<Control>t"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.new_document();
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "open", &["<Control>o"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.open_dialog();
            }
        });
        let open_menu_button = open_button.clone();
        add_window_action(
            application,
            &window,
            "focus-search",
            &["<Control>k"],
            move || {
                open_menu_button.popup();
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "save", &["<Control>s"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.save_current();
            }
        });
        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "save-as",
            &["<Control><Shift>s"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.save_current_as();
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "print", &["<Control>p"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.print_current();
            }
        });
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "undo", &["<Control>z"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.undo_current();
            }
        });
        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "redo",
            &["<Control><Shift>z", "<Control>y"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.redo_current();
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "close-tab",
            &["<Control>w"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.close_current_tab();
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "find", &["<Control>f"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.show_find(false);
            }
        });
        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "replace",
            &["<Control>h"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.show_find(true);
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(
            application,
            &window,
            "settings",
            &["<Control>comma"],
            move || {
                if let Some(editor) = weak.upgrade() {
                    editor.open_settings();
                }
            },
        );
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "about", &[], move || {
            if let Some(editor) = weak.upgrade() {
                editor.show_about();
            }
        });
        let weak = Rc::downgrade(&editor);
        add_window_action(application, &window, "quit", &["<Control>q"], move || {
            if let Some(editor) = weak.upgrade() {
                editor.window.close();
            }
        });

        let weak = Rc::downgrade(&editor);
        window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.handle_window_close();
            }
            gtk::glib::Propagation::Proceed
        });

        editor.apply_settings();

        let weak = Rc::downgrade(&editor);
        gtk::glib::timeout_add_seconds_local(2, move || {
            if let Some(editor) = weak.upgrade() {
                editor.check_external_changes();
            }
            gtk::glib::ControlFlow::Continue
        });

        let restored = editor
            .settings
            .borrow()
            .restore_session
            .then(|| editor.restore_session())
            .unwrap_or(false);
        if !restored {
            let document = editor.add_document(None);
            editor.refresh_current();
            document.view.grab_focus();
        }
        editor.refresh_recent_documents();
        editor
    }

    fn current_document(&self) -> Option<Rc<Document>> {
        let page = self.tab_view.selected_page()?;
        self.documents
            .borrow()
            .iter()
            .find(|document| document.tab_page == page)
            .cloned()
    }

    fn print_current(self: &Rc<Self>) {
        let Some(document) = self.current_document() else {
            self.show_error("Print", "No document is open");
            return;
        };
        let settings = self.settings.borrow().clone();
        let compositor = gsv::PrintCompositor::new(&document.buffer);
        compositor.set_wrap_mode(if settings.wrap {
            gtk::WrapMode::WordChar
        } else {
            gtk::WrapMode::None
        });
        compositor.set_highlight_syntax(true);
        compositor.set_print_line_numbers(1);
        compositor.set_print_header(true);
        compositor.set_print_footer(true);
        compositor.set_body_font_name(&format!("{} {}", settings.font, settings.font_size.max(1)));
        compositor.set_header_font_name(Some("Sans 9"));
        compositor.set_footer_font_name(Some("Sans 9"));

        let operation = gtk::PrintOperation::new();
        operation.set_unit(gtk::Unit::Points);
        let paginate_compositor = compositor.clone();
        operation.connect_paginate(move |operation, context| {
            let ok = paginate_compositor.paginate(context);
            if ok {
                operation.set_n_pages(paginate_compositor.n_pages());
            }
            ok
        });
        let draw_compositor = compositor.clone();
        operation.connect_draw_page(move |_, context, page_nr| {
            draw_compositor.draw_page(context, page_nr);
        });

        match operation.run(gtk::PrintOperationAction::PrintDialog, Some(&self.window)) {
            Ok(gtk::PrintOperationResult::Error) => {
                if let Some(error) = operation.error() {
                    self.show_error("Print failed", &error.to_string());
                }
            }
            Ok(gtk::PrintOperationResult::Apply) => {
                self.status.set_text("Printed document");
            }
            Ok(_) => {}
            Err(error) => self.show_error("Print failed", &error.to_string()),
        }
    }

    fn undo_current(&self) {
        if let Some(document) = self.current_document() {
            document.buffer.undo();
        }
    }

    fn redo_current(&self) {
        if let Some(document) = self.current_document() {
            document.buffer.redo();
        }
    }

    fn add_document(self: &Rc<Self>, path: Option<&Path>) -> Rc<Document> {
        let buffer = gsv::Buffer::new(None);
        buffer.set_highlight_syntax(true);
        buffer.set_highlight_matching_brackets(true);

        let view = gsv::View::new();
        view.set_buffer(Some(&buffer));
        view.set_monospace(true);
        view.add_css_class("sagitta-editor");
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
        if let Some(tag) = spell_adapter.tag() {
            tag.set_underline(gtk::pango::Underline::Error);
            tag.set_underline_rgba(Some(&gtk::gdk::RGBA::new(0.93, 0.36, 0.36, 1.0)));
        }
        spell_adapter.set_enabled(spell_checker.language().is_some());
        spell_adapter.invalidate_all();
        recheck_after_paste(&buffer, &spell_adapter);
        clipboard::install_paste_handler(&view, &buffer, &spell_adapter);
        view.set_extra_menu(Some(&spell_adapter.menu_model()));
        view.insert_action_group("spelling", Some(&spell_adapter));

        // Move the insertion cursor to the word under the pointer before the
        // default context menu opens, so libspelling can offer suggestions for
        // the word that was actually right-clicked.
        let context = gtk::GestureClick::new();
        context.set_button(3);
        context.set_propagation_phase(gtk::PropagationPhase::Capture);
        let context_view = view.clone();
        let context_buffer = buffer.clone();
        context.connect_pressed(move |_, _, x, y| {
            let (bx, by) = context_view.window_to_buffer_coords(
                gtk::TextWindowType::Widget,
                x as i32,
                y as i32,
            );
            if let Some(iter) = context_view.iter_at_location(bx, by) {
                let inside_selection = context_buffer
                    .selection_bounds()
                    .map(|(start, end)| {
                        iter.offset() >= start.offset() && iter.offset() <= end.offset()
                    })
                    .unwrap_or(false);
                if !inside_selection {
                    context_buffer.place_cursor(&iter);
                }
            }
        });
        view.add_controller(context);

        let scrolled = gtk::ScrolledWindow::builder()
            .child(&view)
            .hexpand(true)
            .vexpand(true)
            .build();
        let map = gsv::Map::new();
        map.set_view(&view);
        map.set_size_request(120, -1);
        map.set_vexpand(true);
        let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        page.set_hexpand(true);
        page.set_vexpand(true);
        page.append(&scrolled);
        page.append(&map);

        let tab_page = self.tab_view.append(&page);
        tab_page.set_title("Untitled");
        let id = self.next_document_id.get();
        self.next_document_id.set(id.saturating_add(1));
        let document = Rc::new(Document {
            id,
            path: RefCell::new(path.map(Path::to_path_buf)),
            buffer,
            view,
            map,
            tab_page: tab_page.clone(),
            search_context: RefCell::new(None),
            spell_checker,
            spell_adapter,
            last_seen_mtime: RefCell::new(None),
            reload_prompt_open: Cell::new(false),
        });
        self.documents.borrow_mut().push(document.clone());
        self.apply_document_settings(&document);

        let weak = Rc::downgrade(self);
        document.buffer.connect_modified_changed(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.refresh_titles();
            }
        });
        self.tab_view.set_selected_page(&tab_page);
        if let Some(path) = path {
            self.load_document(&document, path);
        } else {
            self.refresh_titles();
        }
        document.view.grab_focus();
        document
    }

    fn apply_document_settings(&self, document: &Document) {
        let settings = self.settings.borrow().clone();
        document.view.set_wrap_mode(if settings.wrap {
            gtk::WrapMode::WordChar
        } else {
            gtk::WrapMode::None
        });
        document.view.set_show_line_numbers(settings.line_numbers);
        document.view.set_auto_indent(settings.auto_indent);
        document
            .view
            .set_insert_spaces_instead_of_tabs(settings.indent_style == "spaces");
        document.view.set_tab_width(settings.tab_width.max(1));
        document
            .view
            .set_indent_width(settings.indent_width.max(1) as i32);
        document
            .view
            .set_show_right_margin(settings.show_right_margin);
        document
            .view
            .set_right_margin_position(settings.right_margin_position.max(1));
        document.map.set_visible(settings.show_overview);
        document
            .spell_adapter
            .set_enabled(settings.spellcheck && document.spell_checker.language().is_some());
        document.spell_adapter.invalidate_all();
        let scheme = self
            .theme_manager
            .scheme(&settings.source_theme)
            .or_else(|| self.theme_manager.scheme(themes::DEFAULT_THEME));
        if let Some(scheme) = scheme {
            document.buffer.set_style_scheme(Some(&scheme));
        }
    }

    fn apply_settings(&self) {
        let settings = self.settings.borrow().clone();
        let scheme = match settings.theme.as_str() {
            "light" => adw::ColorScheme::ForceLight,
            "dark" => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        };
        adw::StyleManager::default().set_color_scheme(scheme);

        let font = settings.font.replace('\\', "\\\\").replace('"', "\\\"");
        let mut css = format!(
            "textview.sagitta-editor {{ font-family: \"{font}\"; font-size: {}pt; }}\n",
            settings.font_size.max(1)
        );
        let mut theme_overlay_active = false;
        if settings.theme == "system" {
            let theme_name = self.interface_settings.string("gtk-theme");
            if let Some(overlay) =
                system_theme_overlay(&theme_name, adw::StyleManager::default().is_dark())
            {
                css.push('\n');
                css.push_str(&overlay);
                theme_overlay_active = true;
            }
        }
        let selected_scheme = self
            .theme_manager
            .scheme(&settings.source_theme)
            .or_else(|| self.theme_manager.scheme(themes::DEFAULT_THEME));
        if settings.recolor_window && !theme_overlay_active {
            if let Some(scheme) = selected_scheme.as_ref() {
                if let Some(recolor) = window_recolor_css(scheme, settings.recolor_headerbar) {
                    css.push('\n');
                    css.push_str(&recolor);
                }
            }
        }
        self.css_provider.load_from_string(&css);

        for document in self.documents.borrow().iter() {
            self.apply_document_settings(document);
        }
    }

    fn save_settings(&self) {
        self.settings.borrow().save();
    }

    fn remember_save_directory(&self, path: &Path) {
        let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        else {
            return;
        };
        let parent = parent.to_string_lossy().to_string();
        if self.settings.borrow().last_save_directory != parent {
            self.settings.borrow_mut().last_save_directory = parent;
            self.save_settings();
        }
    }

    fn refresh_titles(&self) {
        for document in self.documents.borrow().iter() {
            let name = document_name(document);
            let marker = if document.buffer.is_modified() {
                "*"
            } else {
                ""
            };
            document.tab_page.set_title(&format!("{name}{marker}"));
            let tooltip = document
                .path
                .borrow()
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "Untitled".to_string());
            document.tab_page.set_tooltip(&tooltip);
        }
        self.refresh_current();
    }

    fn refresh_current(&self) {
        let Some(document) = self.current_document() else {
            self.header_title.set_text("Sagitta");
            self.window.set_title(Some("Sagitta"));
            self.status.set_text("No document");
            return;
        };
        let name = document_name(&document);
        let marker = if document.buffer.is_modified() {
            "*"
        } else {
            ""
        };
        let title = format!("{name}{marker} — Sagitta");
        self.header_title.set_text(&title);
        self.window.set_title(Some(&title));
        let status = document
            .path
            .borrow()
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Untitled".to_string());
        self.status.set_text(&status);
    }

    fn new_document(self: &Rc<Self>) {
        self.add_document(None);
    }

    fn refresh_recent_documents(self: &Rc<Self>) {
        let documents = recent::documents();
        let filtered = recent::filter(&documents, &self.recent_search.text());
        let now = gtk::glib::DateTime::now_utc()
            .map(|date| date.to_unix())
            .unwrap_or(0);

        self.recent_list.remove_all();
        let mut rows = self.recent_rows.borrow_mut();
        rows.clear();
        for document in filtered {
            let row = self.build_recent_row(document, now);
            self.recent_list.append(&row);
            rows.push((row, document.path.clone()));
        }
        let has_documents = !rows.is_empty();
        drop(rows);
        if has_documents {
            self.recent_stack.set_visible_child_name("recent");
        } else {
            self.recent_stack.set_visible_child_name("empty");
        }
    }

    fn build_recent_row(
        self: &Rc<Self>,
        document: &recent::RecentDocument,
        now: i64,
    ) -> gtk::ListBoxRow {
        let title = gtk::Label::new(Some(&document.display_name));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::Middle);

        let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_box.set_hexpand(true);
        text_box.append(&title);
        if !document.location.is_empty() {
            let location = gtk::Label::new(Some(&document.location));
            location.set_xalign(0.0);
            location.set_hexpand(true);
            location.set_ellipsize(gtk::pango::EllipsizeMode::Start);
            location.add_css_class("caption");
            location.add_css_class("dim-label");
            text_box.append(&location);
        }

        let age_text = recent::relative_age(document.visited, now);
        let age = gtk::Label::new(Some(&age_text));
        age.set_valign(gtk::Align::Center);
        age.add_css_class("caption");
        age.add_css_class("dim-label");
        age.set_visible(!age_text.is_empty());

        let remove = gtk::Button::from_icon_name("window-close-symbolic");
        remove.add_css_class("flat");
        remove.add_css_class("circular");
        remove.set_valign(gtk::Align::Center);
        remove.set_tooltip_text(Some("Remove from recent documents"));
        let weak = Rc::downgrade(self);
        let path = document.path.clone();
        remove.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                recent::remove(&path);
                editor.refresh_recent_documents();
            }
        });

        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row_box.set_margin_top(6);
        row_box.set_margin_bottom(6);
        row_box.set_margin_start(10);
        row_box.set_margin_end(6);
        row_box.append(&text_box);
        row_box.append(&age);
        row_box.append(&remove);

        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&row_box));
        row.set_tooltip_text(Some(&document.path.display().to_string()));
        row
    }

    fn open_recent_document(self: &Rc<Self>, path: &Path) {
        if !path.is_file() {
            recent::remove(path);
            self.refresh_recent_documents();
            return;
        }
        self.recent_popover.set_visible(false);
        let _ = self.open_path(path);
        if let Some(document) = self.current_document() {
            document.view.grab_focus();
        }
    }

    fn open_dialog(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Open document");
        dialog.set_modal(true);
        let initial = self
            .current_document()
            .and_then(|document| {
                document
                    .path
                    .borrow()
                    .as_ref()
                    .and_then(|path| path.parent())
                    .filter(|parent| parent.is_dir())
                    .map(Path::to_path_buf)
            })
            .or_else(|| remembered_save_directory(&self.settings.borrow()));
        if let Some(parent) = initial {
            dialog.set_initial_folder(Some(&gio::File::for_path(parent)));
        }
        let weak = Rc::downgrade(self);
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let Ok(file) = result else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            if let Some(editor) = weak.upgrade() {
                let _ = editor.open_path(&path);
            }
        });
    }

    fn open_path(self: &Rc<Self>, path: &Path) -> Option<Rc<Document>> {
        if let Some(message) = directory_open_error(path) {
            self.show_error("Cannot open folder", &message);
            return None;
        }
        if let Some(document) = self.current_document() {
            if self.is_pristine(&document) {
                self.load_document(&document, path);
                return Some(document);
            }
        }
        Some(self.add_document(Some(path)))
    }

    fn open_path_at(
        self: &Rc<Self>,
        path: &Path,
        line: Option<u32>,
        search: Option<&str>,
        case_sensitive: bool,
        regex: bool,
    ) {
        let Some(document) = self.open_path(path) else {
            return;
        };
        self.tab_view.set_selected_page(&document.tab_page);
        self.refresh_current();
        document.view.grab_focus();
        if let Some(line) = line {
            self.reveal_line(&document, line);
        }
        if let Some(search) = search {
            self.case_button.set_active(case_sensitive);
            self.regex_button.set_active(regex);
            self.find_entry.set_text(search);
            self.find_revealer.set_reveal_child(true);
            self.replace_row.set_visible(false);
            if let Some(line) = line {
                self.reveal_line(&document, line);
            }
            self.find_next(false);
        }
    }

    fn reveal_line(&self, document: &Rc<Document>, line: u32) {
        let mut iter = document
            .buffer
            .iter_at_line(line.saturating_sub(1) as i32)
            .unwrap_or_else(|| document.buffer.end_iter());
        document.buffer.place_cursor(&iter);
        document
            .view
            .scroll_to_iter(&mut iter, 0.15, false, 0.0, 0.0);
    }

    fn is_pristine(&self, document: &Document) -> bool {
        document.path.borrow().is_none()
            && !document.buffer.is_modified()
            && document.buffer.char_count() == 0
    }

    fn load_document(&self, document: &Document, path: &Path) {
        if let Some(message) = directory_open_error(path) {
            self.show_error("Cannot open folder", &message);
            return;
        }
        match std::fs::read_to_string(path) {
            Ok(text) => {
                document.buffer.set_text(&text);
                document.buffer.set_language(
                    gsv::LanguageManager::default()
                        .guess_language(Some(path.to_string_lossy().as_ref()), None)
                        .as_ref(),
                );
                *document.path.borrow_mut() = Some(path.to_path_buf());
                document.buffer.set_modified(false);
                document.buffer.place_cursor(&document.buffer.start_iter());
                document.search_context.borrow_mut().take();
                self.record_mtime(document, path);
                recent::add(path);
                self.refresh_titles();
            }
            Err(error) => {
                self.show_error(
                    "Could not open file",
                    &format!("{}: {error}", path.display()),
                );
            }
        }
    }

    fn record_mtime(&self, document: &Document, path: &Path) {
        let mtime = std::fs::metadata(path)
            .ok()
            .and_then(|metadata| metadata.modified().ok());
        *document.last_seen_mtime.borrow_mut() = mtime;
    }

    fn check_external_changes(self: &Rc<Self>) {
        let documents = self.documents.borrow().clone();
        for document in documents {
            if document.reload_prompt_open.get() {
                continue;
            }
            let Some(path) = document.path.borrow().clone() else {
                continue;
            };
            let Some(mtime) = *document.last_seen_mtime.borrow() else {
                continue;
            };
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            let Ok(current) = metadata.modified() else {
                continue;
            };
            if current == mtime {
                continue;
            }
            if document.buffer.is_modified() {
                *document.last_seen_mtime.borrow_mut() = Some(current);
                self.prompt_reload(&document, &path);
            } else {
                self.load_document(&document, &path);
            }
        }
    }

    fn prompt_reload(self: &Rc<Self>, document: &Rc<Document>, path: &Path) {
        document.reload_prompt_open.set(true);
        let dialog = adw::AlertDialog::builder()
            .heading("File changed on disk")
            .body(format!(
                "{} was modified outside of Sagitta. Reload it and lose your unsaved changes?",
                document_name(document)
            ))
            .build();
        dialog.add_response("keep", "Keep my changes");
        dialog.add_response("reload", "Reload");
        dialog.set_response_appearance("reload", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("keep"));
        dialog.set_close_response("keep");
        let weak = Rc::downgrade(self);
        let document = document.clone();
        let path = path.to_path_buf();
        dialog.connect_response(None, move |_, response| {
            if let Some(editor) = weak.upgrade() {
                document.reload_prompt_open.set(false);
                if response == "reload"
                    && editor
                        .documents
                        .borrow()
                        .iter()
                        .any(|open| Rc::ptr_eq(open, &document))
                {
                    editor.load_document(&document, &path);
                }
            }
        });
        dialog.present(Some(&self.window));
    }

    fn save_current(self: &Rc<Self>) {
        if let Some(document) = self.current_document() {
            self.save_document(&document);
        }
    }

    fn save_current_as(self: &Rc<Self>) {
        if let Some(document) = self.current_document() {
            self.save_dialog(&document);
        }
    }

    fn save_document(self: &Rc<Self>, document: &Rc<Document>) {
        let existing = document.path.borrow().clone();
        if let Some(path) = existing {
            self.write_document(document, &path);
        } else {
            self.save_dialog(document);
        }
    }

    fn save_dialog(self: &Rc<Self>, document: &Rc<Document>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Save document");
        dialog.set_modal(true);
        let name = document
            .path
            .borrow()
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled.txt".to_string());
        dialog.set_initial_name(Some(&name));
        let initial = document
            .path
            .borrow()
            .as_ref()
            .and_then(|path| path.parent())
            .filter(|parent| parent.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| remembered_save_directory(&self.settings.borrow()));
        if let Some(parent) = initial {
            dialog.set_initial_folder(Some(&gio::File::for_path(parent)));
        }
        let weak = Rc::downgrade(self);
        let document = document.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let Ok(file) = result else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            if let Some(editor) = weak.upgrade() {
                editor.write_document(&document, &path);
            }
        });
    }

    fn write_document(&self, document: &Document, path: &Path) {
        if let Err(error) = self.write_document_result(document, path) {
            self.show_error("Could not save file", &error);
        }
    }

    fn write_document_result(&self, document: &Document, path: &Path) -> Result<(), String> {
        let start = document.buffer.start_iter();
        let end = document.buffer.end_iter();
        let text = document.buffer.text(&start, &end, true);
        std::fs::write(path, text.as_str())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        *document.path.borrow_mut() = Some(path.to_path_buf());
        document.buffer.set_language(
            gsv::LanguageManager::default()
                .guess_language(Some(path.to_string_lossy().as_ref()), None)
                .as_ref(),
        );
        document.buffer.set_modified(false);
        document.search_context.borrow_mut().take();
        self.record_mtime(document, path);
        self.remember_save_directory(path);
        recent::add(path);
        self.refresh_titles();
        Ok(())
    }

    fn close_current_tab(self: &Rc<Self>) {
        if let Some(document) = self.current_document() {
            self.tab_view.close_page(&document.tab_page);
        }
    }

    fn sync_tab_order(self: &Rc<Self>) {
        let mut documents = self.documents.borrow_mut();
        documents.sort_by_key(|document| self.tab_view.page_position(&document.tab_page));
    }

    fn finish_close_page(self: &Rc<Self>, view: &adw::TabView, page: &adw::TabPage) {
        let removed = {
            let mut documents = self.documents.borrow_mut();
            documents
                .iter()
                .position(|document| document.tab_page == *page)
                .map(|index| documents.remove(index))
        };
        if removed.is_none() {
            view.close_page_finish(page, false);
            return;
        }
        view.close_page_finish(page, true);
        if self.documents.borrow().is_empty() {
            self.add_document(None);
        }
        self.refresh_titles();
    }

    fn handle_tab_close(
        self: &Rc<Self>,
        view: &adw::TabView,
        page: &adw::TabPage,
    ) -> gtk::glib::Propagation {
        let document = self
            .documents
            .borrow()
            .iter()
            .find(|document| document.tab_page == *page)
            .cloned();
        let Some(document) = document else {
            view.close_page_finish(page, false);
            return gtk::glib::Propagation::Stop;
        };
        if !document.buffer.is_modified() {
            self.finish_close_page(view, page);
            return gtk::glib::Propagation::Stop;
        }

        if view.selected_page().as_ref() != Some(page) {
            view.set_selected_page(page);
        }
        let dialog = adw::AlertDialog::builder()
            .heading("Discard unsaved changes?")
            .body(format!("{} has unsaved changes.", document_name(&document)))
            .build();
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("discard", "Discard");
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        let view = view.clone();
        let page = page.clone();
        dialog.connect_response(None, move |_, response| {
            if let Some(editor) = weak.upgrade() {
                if response == "discard" {
                    editor.finish_close_page(&view, &page);
                } else {
                    view.close_page_finish(&page, false);
                }
            }
        });
        dialog.present(Some(&self.window));
        gtk::glib::Propagation::Stop
    }

    fn save_session(&self) {
        let documents = self
            .documents
            .borrow()
            .iter()
            .map(|document| {
                let path = document.path.borrow().clone();
                let draft = if document.buffer.is_modified() || path.is_none() {
                    let start = document.buffer.start_iter();
                    let end = document.buffer.end_iter();
                    Some(document.buffer.text(&start, &end, true).to_string())
                } else {
                    None
                };
                SessionDocument {
                    path,
                    draft,
                    cursor: document.buffer.cursor_position(),
                }
            })
            .collect();
        session::save(&Session {
            documents,
            active: self
                .tab_view
                .selected_page()
                .map(|page| self.tab_view.page_position(&page).max(0) as usize)
                .unwrap_or(0),
        });
    }

    fn restore_session(self: &Rc<Self>) -> bool {
        let Some(saved) = session::load() else {
            return false;
        };
        let Session { documents, active } = saved;
        if documents.is_empty() {
            return false;
        }
        for entry in documents {
            let document = self.add_document(None);
            *document.path.borrow_mut() = entry.path.clone();
            if let Some(path) = &entry.path {
                document.buffer.set_language(
                    gsv::LanguageManager::default()
                        .guess_language(Some(path.to_string_lossy().as_ref()), None)
                        .as_ref(),
                );
            }
            if let Some(draft) = entry.draft {
                let has_path = document.path.borrow().is_some();
                document.buffer.set_text(&draft);
                document.buffer.set_modified(has_path || !draft.is_empty());
                if let Some(path) = &entry.path {
                    self.record_mtime(&document, path);
                }
            } else if let Some(path) = &entry.path {
                self.load_document(&document, path);
            }
            let cursor = entry.cursor.clamp(0, document.buffer.char_count());
            document
                .buffer
                .place_cursor(&document.buffer.iter_at_offset(cursor));
            document.search_context.borrow_mut().take();
        }
        let target = {
            let documents = self.documents.borrow();
            let index = active.min(documents.len().saturating_sub(1));
            documents
                .get(index)
                .map(|document| document.tab_page.clone())
        };
        if let Some(page) = target {
            self.tab_view.set_selected_page(&page);
        }
        self.refresh_titles();
        if let Some(document) = self.current_document() {
            document.view.grab_focus();
        }
        true
    }

    fn handle_window_close(&self) {
        let settings = self.settings.borrow().clone();
        if settings.restore_session {
            self.save_session();
        } else {
            session::clear();
        }
        if settings.save_unsaved_on_close && !settings.unsaved_location.trim().is_empty() {
            if let Err(error) = self.save_unsaved_files(Path::new(&settings.unsaved_location)) {
                eprintln!("Sagitta: could not save unsaved files: {error}");
            }
        }
    }

    fn save_unsaved_files(&self, directory: &Path) -> Result<(), String> {
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
        for document in self.documents.borrow().iter() {
            let path = document.path.borrow().clone();
            if !document.buffer.is_modified() && path.is_some() {
                continue;
            }
            let start = document.buffer.start_iter();
            let end = document.buffer.end_iter();
            let text = document.buffer.text(&start, &end, true).to_string();
            if path.is_none() && text.is_empty() {
                continue;
            }
            let name = path
                .as_ref()
                .and_then(|path| path.file_name())
                .and_then(|name| name.to_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| "Untitled.txt".to_string());
            let target = unique_path(directory, &name);
            std::fs::write(&target, text.as_bytes())
                .map_err(|error| format!("could not write {}: {error}", target.display()))?;
        }
        Ok(())
    }

    fn show_find(&self, replace: bool) {
        self.find_revealer.set_reveal_child(true);
        self.replace_row.set_visible(replace);
        self.find_entry.grab_focus();
        if !self.find_entry.text().is_empty() {
            self.find_next(false);
        }
    }

    fn hide_find(&self) {
        for document in self.documents.borrow().iter() {
            if let Some(context) = document.search_context.borrow().as_ref() {
                context.set_highlight(false);
            }
        }
        self.find_revealer.set_reveal_child(false);
    }

    fn search_context(&self, document: &Rc<Document>) -> gsv::SearchContext {
        let mut slot = document.search_context.borrow_mut();
        let context = slot.clone().unwrap_or_else(|| {
            gsv::SearchContext::new(&document.buffer, Some(&self.search_settings))
        });
        context.set_highlight(true);
        *slot = Some(context.clone());
        context
    }

    fn find_next(&self, backward: bool) {
        let Some(document) = self.current_document() else {
            return;
        };
        let context = self.search_context(&document);
        let start_offset = if let Some((start, end)) = document.buffer.selection_bounds() {
            if backward {
                start.offset()
            } else {
                end.offset()
            }
        } else {
            document.buffer.cursor_position()
        };
        let iter = document.buffer.iter_at_offset(start_offset);
        let result = if backward {
            context.backward(&iter)
        } else {
            context.forward(&iter)
        };
        match result {
            Some((mut start, end, wrapped)) => {
                document.buffer.select_range(&start, &end);
                document
                    .view
                    .scroll_to_iter(&mut start, 0.1, false, 0.0, 0.0);
                self.find_status
                    .set_text(if wrapped { "Wrapped" } else { "" });
            }
            None => self.find_status.set_text("No matches"),
        }
    }

    fn replace_next(&self) {
        let Some(document) = self.current_document() else {
            return;
        };
        let context = self.search_context(&document);
        let start_offset = document
            .buffer
            .selection_bounds()
            .map(|(start, _)| start.offset())
            .unwrap_or_else(|| document.buffer.cursor_position());
        let iter = document.buffer.iter_at_offset(start_offset);
        let Some((mut start, mut end, _)) = context.forward(&iter) else {
            self.find_status.set_text("No matches");
            return;
        };
        let replacement = self.replace_entry.text().to_string();
        if let Err(error) = context.replace(&mut start, &mut end, replacement.as_str()) {
            self.find_status.set_text(&error.to_string());
        }
    }

    fn replace_all(&self) {
        let Some(document) = self.current_document() else {
            return;
        };
        let context = self.search_context(&document);
        let replacement = self.replace_entry.text().to_string();
        let mut count = 0u32;
        let mut from = document.buffer.start_iter();
        loop {
            let Some((mut start, mut end, _)) = context.forward(&from) else {
                break;
            };
            if let Err(error) = context.replace(&mut start, &mut end, replacement.as_str()) {
                self.find_status.set_text(&error.to_string());
                return;
            }
            count += 1;
            from = end;
            if count >= 100_000 {
                break;
            }
        }
        self.find_status.set_text(&format!(
            "Replaced {count} match{}",
            if count == 1 { "" } else { "es" }
        ));
    }

    fn open_settings(self: &Rc<Self>) {
        if let Some(window) = self.settings_window.borrow().clone() {
            window.present();
            return;
        }

        let window = adw::Window::builder()
            .title("Sagitta Settings")
            .transient_for(&self.window)
            .modal(true)
            .default_width(540)
            .default_height(560)
            .build();
        let header = adw::HeaderBar::new();

        let page = adw::PreferencesPage::new();
        let appearance = adw::PreferencesGroup::new();
        appearance.set_title("Appearance");

        let theme_row = adw::ComboRow::new();
        theme_row.set_title("Window theme");
        let window_themes = gtk::StringList::new(&["System", "Light", "Dark"]);
        theme_row.set_model(Some(&window_themes));
        theme_row.set_selected(theme_index(&self.settings.borrow().theme));
        appearance.add(&theme_row);

        let theme_options = themes::options(&self.theme_manager);
        let theme_names: Vec<&str> = theme_options
            .iter()
            .map(|(_, name)| name.as_str())
            .collect();
        let theme_ids = Rc::new(RefCell::new(
            theme_options
                .iter()
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>(),
        ));
        let theme_model = gtk::StringList::new(&theme_names);
        let source_theme_row = adw::ComboRow::new();
        source_theme_row.set_title("Editor theme");
        source_theme_row.set_model(Some(&theme_model));
        let current_source_theme = self.settings.borrow().source_theme.clone();
        let selected_source_theme = theme_ids
            .borrow()
            .iter()
            .position(|id| id == &current_source_theme)
            .unwrap_or(0);
        source_theme_row.set_selected(selected_source_theme as u32);
        appearance.add(&source_theme_row);

        let recolor_row = adw::SwitchRow::new();
        recolor_row.set_title("Recolor window from editor theme");
        recolor_row
            .set_subtitle("Derive window colors from the editor theme; ignored under System when a Sweet/Space overlay is active");
        recolor_row.set_active(self.settings.borrow().recolor_window);
        appearance.add(&recolor_row);

        let recolor_headerbar_row = adw::SwitchRow::new();
        recolor_headerbar_row.set_title("Recolor header and search bars");
        recolor_headerbar_row.set_subtitle(
            "Header bar, search bar, and document path bar; tabs follow the system theme",
        );
        recolor_headerbar_row.set_active(self.settings.borrow().recolor_headerbar);
        recolor_headerbar_row.set_sensitive(self.settings.borrow().recolor_window);
        appearance.add(&recolor_headerbar_row);

        let import_row = adw::ActionRow::new();
        import_row.set_title("Import custom theme");
        import_row.set_subtitle("Choose a GtkSourceView 5 XML style scheme");
        let import_button = gtk::Button::with_label("Choose…");
        import_button.set_valign(gtk::Align::Center);
        import_row.add_suffix(&import_button);
        appearance.add(&import_row);

        let font_row = adw::EntryRow::new();
        font_row.set_title("Font family");
        font_row.set_text(&self.settings.borrow().font);
        appearance.add(&font_row);

        let font_size_row = adw::SpinRow::with_range(8.0, 48.0, 1.0);
        font_size_row.set_title("Font size");
        font_size_row.set_value(self.settings.borrow().font_size as f64);
        appearance.add(&font_size_row);

        page.add(&appearance);

        let editor_group = adw::PreferencesGroup::new();
        editor_group.set_title("Editor");

        let auto_indent_row = adw::SwitchRow::new();
        auto_indent_row.set_title("Auto indentation");
        auto_indent_row.set_active(self.settings.borrow().auto_indent);
        editor_group.add(&auto_indent_row);

        let indent_style_row = adw::ComboRow::new();
        indent_style_row.set_title("Indent using");
        let indent_styles = gtk::StringList::new(&["Tabs", "Spaces"]);
        indent_style_row.set_model(Some(&indent_styles));
        indent_style_row.set_selected(if self.settings.borrow().indent_style == "spaces" {
            1
        } else {
            0
        });
        editor_group.add(&indent_style_row);

        let tab_width_row = adw::SpinRow::with_range(1.0, 32.0, 1.0);
        tab_width_row.set_title("Spaces per tab");
        tab_width_row.set_value(self.settings.borrow().tab_width as f64);
        editor_group.add(&tab_width_row);

        let indent_width_row = adw::SpinRow::with_range(1.0, 32.0, 1.0);
        indent_width_row.set_title("Spaces per indent");
        indent_width_row.set_value(self.settings.borrow().indent_width as f64);
        editor_group.add(&indent_width_row);

        let wrap_row = adw::SwitchRow::new();
        wrap_row.set_title("Line wrap");
        wrap_row.set_active(self.settings.borrow().wrap);
        editor_group.add(&wrap_row);

        let right_margin_row = adw::SwitchRow::new();
        right_margin_row.set_title("Show right margin");
        right_margin_row.set_active(self.settings.borrow().show_right_margin);
        editor_group.add(&right_margin_row);

        let right_margin_position_row = adw::SpinRow::with_range(40.0, 200.0, 1.0);
        right_margin_position_row.set_title("Right margin column");
        right_margin_position_row.set_value(self.settings.borrow().right_margin_position as f64);
        right_margin_position_row.set_sensitive(self.settings.borrow().show_right_margin);
        editor_group.add(&right_margin_position_row);

        let lines_row = adw::SwitchRow::new();
        lines_row.set_title("Show line numbers");
        lines_row.set_active(self.settings.borrow().line_numbers);
        editor_group.add(&lines_row);

        let overview_row = adw::SwitchRow::new();
        overview_row.set_title("Display overall map");
        overview_row.set_active(self.settings.borrow().show_overview);
        editor_group.add(&overview_row);

        let spell_row = adw::SwitchRow::new();
        spell_row.set_title("Spell checking");
        spell_row.set_active(self.settings.borrow().spellcheck);
        editor_group.add(&spell_row);

        page.add(&editor_group);

        let session_group = adw::PreferencesGroup::new();
        session_group.set_title("Session and recovery");

        let restore_row = adw::SwitchRow::new();
        restore_row.set_title("Restore Session");
        restore_row.set_active(self.settings.borrow().restore_session);
        session_group.add(&restore_row);

        let save_unsaved_row = adw::SwitchRow::new();
        save_unsaved_row.set_title("Save unsaved files on close");
        save_unsaved_row.set_active(self.settings.borrow().save_unsaved_on_close);
        session_group.add(&save_unsaved_row);

        let location_row = adw::ActionRow::new();
        location_row.set_title("Unsaved files location");
        let location = self.settings.borrow().unsaved_location.clone();
        location_row.set_subtitle(if location.is_empty() {
            "Not set"
        } else {
            &location
        });
        let choose_location_button = gtk::Button::with_label("Choose…");
        choose_location_button.set_valign(gtk::Align::Center);
        location_row.add_suffix(&choose_location_button);
        session_group.add(&location_row);

        page.add(&session_group);

        let defaults_group = adw::PreferencesGroup::new();
        defaults_group.set_title("Default applications");
        let text_editor_row = adw::ActionRow::new();
        text_editor_row.set_title("Default text editor");
        text_editor_row.set_subtitle(&text_editor_default_subtitle());
        let make_default_button = gtk::Button::with_label("Set as Default");
        make_default_button.set_valign(gtk::Align::Center);
        text_editor_row.add_suffix(&make_default_button);
        let text_editor_row_for_button = text_editor_row.clone();
        make_default_button.connect_clicked(move |_| match set_sagitta_as_default_text_editor() {
            Ok(_) => {
                text_editor_row_for_button.set_subtitle("Currently: Sagitta");
            }
            Err(error) => {
                text_editor_row_for_button.set_subtitle(&format!("Could not set default: {error}"));
            }
        });
        defaults_group.add(&text_editor_row);
        page.add(&defaults_group);

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&page));
        window.set_content(Some(&toolbar));

        let weak = Rc::downgrade(self);
        theme_row.connect_selected_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                let theme = theme_name(row.selected());
                editor.settings.borrow_mut().theme = theme.to_string();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        let source_theme_ids = theme_ids.clone();
        source_theme_row.connect_selected_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                let Some(id) = source_theme_ids
                    .borrow()
                    .get(row.selected() as usize)
                    .cloned()
                else {
                    return;
                };
                editor.settings.borrow_mut().source_theme = id;
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        let import_window = self.window.clone();
        let import_row_widget = source_theme_row.clone();
        let import_theme_ids = theme_ids.clone();
        import_button.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::new();
            dialog.set_title("Choose a GtkSourceView theme");
            dialog.set_modal(true);
            let weak = weak.clone();
            let source_row = import_row_widget.clone();
            let ids = import_theme_ids.clone();
            dialog.open(
                Some(&import_window),
                gio::Cancellable::NONE,
                move |result| {
                    let Ok(file) = result else {
                        return;
                    };
                    let Some(path) = file.path() else {
                        return;
                    };
                    let Some(editor) = weak.upgrade() else {
                        return;
                    };
                    let id = match themes::import_file(&path) {
                        Ok(id) => id,
                        Err(error) => {
                            editor.show_error("Could not import theme", &error);
                            return;
                        }
                    };
                    editor.theme_manager.force_rescan();
                    if editor.theme_manager.scheme(&id).is_none() {
                        themes::remove_theme(&id);
                        editor.show_error(
                            "Could not import theme",
                            "GtkSourceView could not load the selected style scheme. Check its XML syntax.",
                        );
                        return;
                    }
                    editor.settings.borrow_mut().source_theme = id.clone();
                    editor.apply_settings();
                    editor.save_settings();
                    let options = themes::options(&editor.theme_manager);
                    let names: Vec<&str> = options
                        .iter()
                        .map(|(_, name)| name.as_str())
                        .collect();
                    let model = gtk::StringList::new(&names);
                    let new_ids: Vec<String> =
                        options.into_iter().map(|(candidate, _)| candidate).collect();
                    *ids.borrow_mut() = new_ids;
                    source_row.set_model(Some(&model));
                    if let Some(index) = ids.borrow().iter().position(|candidate| candidate == &id) {
                        source_row.set_selected(index as u32);
                    }
                },
            );
        });
        let weak = Rc::downgrade(self);
        font_row.connect_changed(move |row| {
            if let Some(editor) = weak.upgrade() {
                let font = row.text().to_string();
                if !font.trim().is_empty() {
                    editor.settings.borrow_mut().font = font;
                    editor.apply_settings();
                    editor.save_settings();
                }
            }
        });
        let weak = Rc::downgrade(self);
        font_size_row.connect_value_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().font_size = row.value().round().max(1.0) as u32;
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        let recolor_headerbar_row_for_toggle = recolor_headerbar_row.clone();
        recolor_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().recolor_window = row.is_active();
                recolor_headerbar_row_for_toggle.set_sensitive(row.is_active());
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        recolor_headerbar_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().recolor_headerbar = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        auto_indent_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().auto_indent = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        indent_style_row.connect_selected_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                let style = if row.selected() == 1 {
                    "spaces"
                } else {
                    "tabs"
                };
                editor.settings.borrow_mut().indent_style = style.to_string();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        tab_width_row.connect_value_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().tab_width = row.value().round().max(1.0) as u32;
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        indent_width_row.connect_value_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().indent_width = row.value().round().max(1.0) as u32;
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        let right_margin_position_row_for_toggle = right_margin_position_row.clone();
        right_margin_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().show_right_margin = row.is_active();
                right_margin_position_row_for_toggle.set_sensitive(row.is_active());
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        right_margin_position_row.connect_value_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().right_margin_position =
                    row.value().round().max(1.0) as u32;
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        wrap_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().wrap = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        lines_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().line_numbers = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        overview_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().show_overview = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        spell_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().spellcheck = row.is_active();
                editor.apply_settings();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        restore_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().restore_session = row.is_active();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        save_unsaved_row.connect_active_notify(move |row| {
            if let Some(editor) = weak.upgrade() {
                editor.settings.borrow_mut().save_unsaved_on_close = row.is_active();
                editor.save_settings();
            }
        });
        let weak = Rc::downgrade(self);
        let location_parent = self.window.clone();
        let location_row_widget = location_row.clone();
        choose_location_button.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::new();
            dialog.set_title("Choose unsaved-files location");
            dialog.set_modal(true);
            let weak = weak.clone();
            let location_row = location_row_widget.clone();
            dialog.select_folder(
                Some(&location_parent),
                gio::Cancellable::NONE,
                move |result| {
                    let Ok(folder) = result else {
                        return;
                    };
                    let Some(path) = folder.path() else {
                        return;
                    };
                    let Some(editor) = weak.upgrade() else {
                        return;
                    };
                    let path = path.display().to_string();
                    editor.settings.borrow_mut().unsaved_location = path.clone();
                    location_row.set_subtitle(&path);
                    editor.save_settings();
                },
            );
        });

        let weak = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                *editor.settings_window.borrow_mut() = None;
            }
            gtk::glib::Propagation::Proceed
        });

        *self.settings_window.borrow_mut() = Some(window.clone());
        window.present();
    }

    fn show_about(&self) {
        let mut builder = gtk::AboutDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .program_name("Sagitta")
            .version(env!("CARGO_PKG_VERSION"))
            .comments("Native text editor for Sirius OS")
            .website("https://github.com/jonathonp3/sirius-os-text-editor")
            .license_type(gtk::License::MitX11);
        // Prefer the application icon so About matches the desktop entry. If
        // the host icon theme does not know it (common when running from source
        // or when a theme drops the legacy icon names), use the icon shipped
        // in the binary instead of a generic legacy icon.
        if let Some(icon_name) = available_app_icon() {
            builder = builder.logo_icon_name(icon_name);
        } else if let Some(logo) = bundled_about_logo() {
            builder = builder.logo(&logo);
        } else {
            builder = builder.logo_icon_name("accessories-text-editor");
        }
        let dialog = builder.build();
        dialog.present();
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

fn available_app_icon() -> Option<&'static str> {
    let display = gtk::gdk::Display::default()?;
    let theme = gtk::IconTheme::for_display(&display);
    theme.has_icon(APP_ICON_NAME).then_some(APP_ICON_NAME)
}

fn bundled_about_logo() -> Option<gtk::gdk::Texture> {
    gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(ABOUT_LOGO_PNG)).ok()
}

fn desktop_entry_available(desktop_id: &str) -> bool {
    gtk::glib::user_data_dir()
        .join("applications")
        .join(desktop_id)
        .exists()
        || std::path::Path::new("/usr/share/applications")
            .join(desktop_id)
            .exists()
}

fn sagitta_desktop_id() -> Option<String> {
    for desktop_id in ["org.siriusos.Sagitta.desktop", "sagitta.desktop"] {
        if desktop_entry_available(desktop_id) {
            return Some(desktop_id.to_string());
        }
    }
    None
}

fn current_default_for_mime(mime: &str) -> Option<String> {
    let output = std::process::Command::new("gio")
        .args(["mime", mime])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let first_line = text.lines().next()?;
    let desktop_id = first_line.split('"').nth(1)?;
    Some(desktop_id.to_string())
}

fn text_editor_display_name(desktop_id: &str) -> String {
    match desktop_id {
        "org.gnome.TextEditor.desktop" | "org.gnome.gedit.desktop" => "Text Editor".to_string(),
        "sagitta.desktop" | "org.siriusos.Sagitta.desktop" => "Sagitta".to_string(),
        _ => desktop_id.to_string(),
    }
}

fn text_editor_default_subtitle() -> String {
    match current_default_for_mime("text/plain") {
        Some(desktop_id) => format!("Currently: {}", text_editor_display_name(&desktop_id)),
        None => "No default text editor detected".to_string(),
    }
}

fn set_mime_default(mime: &str, desktop_id: &str) -> Result<(), String> {
    if let Ok(output) = std::process::Command::new("gio")
        .args(["mime", mime, desktop_id])
        .output()
    {
        if output.status.success() {
            return Ok(());
        }
    }
    match std::process::Command::new("xdg-mime")
        .args(["default", desktop_id, mime])
        .output()
    {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if message.is_empty() {
                format!("could not set {mime}")
            } else {
                message
            })
        }
        Err(error) => Err(format!("could not run xdg-mime: {error}")),
    }
}

fn set_sagitta_as_default_text_editor() -> Result<String, String> {
    let desktop_id = sagitta_desktop_id().ok_or_else(|| {
        "No installed Sagitta desktop entry found; integrate Sagitta with Gearlever first"
            .to_string()
    })?;
    let mut failures = 0;
    for mime in TEXT_MIME_TYPES {
        if set_mime_default(mime, &desktop_id).is_err() {
            failures += 1;
        }
    }
    if failures == 0 {
        Ok(desktop_id)
    } else {
        Err(format!(
            "could not set {failures} of {} text associations",
            TEXT_MIME_TYPES.len()
        ))
    }
}

fn document_name(document: &Document) -> String {
    document
        .path
        .borrow()
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".to_string())
}

fn recheck_after_paste(buffer: &gsv::Buffer, adapter: &libspelling::TextBufferAdapter) {
    let adapter = adapter.clone();
    buffer.connect_paste_done(move |buffer, _| {
        let adapter = adapter.clone();
        let buffer = buffer.clone();
        gtk::glib::idle_add_local_once(move || {
            if buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), true)
                .trim()
                .is_empty()
            {
                return;
            }
            adapter.invalidate_all();
        });
    });
}

fn scheme_color(
    scheme: &gsv::StyleScheme,
    style_id: &str,
    foreground: bool,
) -> Option<gtk::gdk::RGBA> {
    let style = scheme.style(style_id)?;
    let value = if foreground {
        style.foreground()?
    } else {
        style.background()?
    };
    gtk::gdk::RGBA::parse(value.as_str()).ok()
}

fn mix_color(left: gtk::gdk::RGBA, right: gtk::gdk::RGBA, level: f64) -> gtk::gdk::RGBA {
    let level = level.clamp(0.0, 1.0) as f32;
    let keep = 1.0 - level;
    gtk::gdk::RGBA::new(
        left.red() * keep + right.red() * level,
        left.green() * keep + right.green() * level,
        left.blue() * keep + right.blue() * level,
        1.0,
    )
}

fn css_color(color: &gtk::gdk::RGBA) -> String {
    format!(
        "rgba({}, {}, {}, {:.3})",
        (color.red() * 255.0).round() as u32,
        (color.green() * 255.0).round() as u32,
        (color.blue() * 255.0).round() as u32,
        color.alpha()
    )
}

fn window_recolor_css(scheme: &gsv::StyleScheme, recolor_headerbar: bool) -> Option<String> {
    if scheme.name().starts_with("Adwaita") {
        return None;
    }
    let text_bg = scheme_color(scheme, "text", false)?;
    let text_fg = scheme_color(scheme, "text", true)?;
    let selection_bg = scheme_color(scheme, "selection", false).unwrap_or(text_bg);
    let selection_fg = scheme_color(scheme, "selection", true).unwrap_or(text_fg);
    let line_bg = scheme_color(scheme, "line-numbers", false).unwrap_or(text_bg);
    let line_fg = scheme_color(scheme, "line-numbers", true).unwrap_or(text_fg);
    let white = gtk::gdk::RGBA::new(1.0, 1.0, 1.0, 1.0);
    let black = gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 1.0);
    let id = scheme.id().to_ascii_lowercase();
    let luminance = (0.299 * (text_bg.red() * 255.0).powi(2)
        + 0.587 * (text_bg.green() * 255.0).powi(2)
        + 0.114 * (text_bg.blue() * 255.0).powi(2))
    .sqrt();
    let is_dark = id.contains("-dark") || luminance <= 127.5;
    let alt = if is_dark { white } else { black };

    let window_bg = if is_dark {
        text_bg
    } else {
        mix_color(text_bg, text_fg, 0.03)
    };
    let window_fg = text_fg;
    let headerbar_bg = if is_dark {
        mix_color(text_bg, white, 0.07)
    } else {
        mix_color(text_bg, white, 0.25)
    };
    let headerbar_fg = text_fg;
    let view_bg = if is_dark {
        mix_color(text_bg, black, 0.1)
    } else {
        mix_color(text_bg, white, 0.3)
    };
    let popover_bg = if is_dark {
        mix_color(text_bg, white, 0.07)
    } else {
        mix_color(text_bg, white, 0.25)
    };
    let dialog_bg = if is_dark {
        mix_color(text_bg, white, 0.07)
    } else {
        text_bg
    };
    let accent_color = mix_color(selection_bg, alt, 0.1);

    let mut css = String::new();
    css.push_str("@define-color window_bg_color ");
    css.push_str(&css_color(&window_bg));
    css.push_str(";\n@define-color window_fg_color ");
    css.push_str(&css_color(&window_fg));
    css.push_str(";\n");
    if recolor_headerbar {
        css.push_str("@define-color headerbar_bg_color ");
        css.push_str(&css_color(&headerbar_bg));
        css.push_str(";\n@define-color headerbar_fg_color ");
        css.push_str(&css_color(&headerbar_fg));
        css.push_str(";\n");
        css.push_str("headerbar, .top-bar { background-color: ");
        css.push_str(&css_color(&headerbar_bg));
        css.push_str("; color: ");
        css.push_str(&css_color(&headerbar_fg));
        css.push_str("; }\n");
        css.push_str(".sagitta-searchbar { background-color: ");
        css.push_str(&css_color(&headerbar_bg));
        css.push_str("; color: ");
        css.push_str(&css_color(&headerbar_fg));
        css.push_str("; }\n");
    } else {
        css.push_str(
            "headerbar, .top-bar { background-color: @headerbar_bg_color; color: @headerbar_fg_color; }\n",
        );
        css.push_str(
            "label.sagitta-statusbar { background-color: @headerbar_bg_color; color: @headerbar_fg_color; }\n",
        );
        css.push_str(
            ".sagitta-searchbar { background-color: @headerbar_bg_color; color: @headerbar_fg_color; }\n",
        );
    }
    css.push_str("@define-color view_bg_color ");
    css.push_str(&css_color(&view_bg));
    css.push_str(";\n@define-color view_fg_color ");
    css.push_str(&css_color(&text_fg));
    css.push_str(";\n@define-color sidebar_bg_color ");
    css.push_str(&css_color(&line_bg));
    css.push_str(";\n@define-color sidebar_fg_color ");
    css.push_str(&css_color(&line_fg));
    css.push_str(";\n@define-color popover_bg_color ");
    css.push_str(&css_color(&popover_bg));
    css.push_str(";\n@define-color popover_fg_color ");
    css.push_str(&css_color(&text_fg));
    css.push_str(";\n@define-color dialog_bg_color ");
    css.push_str(&css_color(&dialog_bg));
    css.push_str(";\n@define-color dialog_fg_color ");
    css.push_str(&css_color(&text_fg));
    css.push_str(";\n@define-color accent_bg_color ");
    css.push_str(&css_color(&selection_bg));
    css.push_str(";\n@define-color accent_fg_color ");
    css.push_str(&css_color(&selection_fg));
    css.push_str(";\n@define-color accent_color ");
    css.push_str(&css_color(&accent_color));
    css.push_str(";\n@define-color card_bg_color rgba(255, 255, 255, 0.8);\n");
    css.push_str("@define-color card_fg_color @window_fg_color;\n");
    css.push_str("@define-color headerbar_border_color @window_fg_color;\n");
    css.push_str("@define-color popover_fg_color @window_fg_color;\n");
    css.push_str("@define-color dialog_fg_color @window_fg_color;\n");
    css.push_str("@define-color dark_fill_bg_color @headerbar_bg_color;\n");
    css.push_str("@define-color sidebar_backdrop_color @window_bg_color;\n");
    css.push_str("@define-color sidebar_fg_color @window_fg_color;\n");
    css.push_str("@define-color view_fg_color @window_fg_color;\n");
    Some(css)
}

fn theme_index(theme: &str) -> u32 {
    match theme {
        "light" => 1,
        "dark" => 2,
        _ => 0,
    }
}

fn theme_name(index: u32) -> &'static str {
    match index {
        1 => "light",
        2 => "dark",
        _ => "system",
    }
}

fn remembered_save_directory(settings: &Settings) -> Option<PathBuf> {
    let value = settings.last_save_directory.trim();
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_dir().then_some(path)
}

fn directory_open_error(path: &Path) -> Option<String> {
    path.is_dir().then(|| {
        format!(
            "{} is a folder. Sagitta can open files only; choose a file inside the folder.",
            path.display()
        )
    })
}

fn command_line_path_argument(argument: &str) -> bool {
    !argument.is_empty()
}

fn unique_path(directory: &Path, name: &str) -> PathBuf {
    let candidate = directory.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Untitled");
    let extension = path.extension().and_then(|extension| extension.to_str());
    let mut index = 2u32;
    loop {
        let file_name = match extension {
            Some(extension) => format!("{stem}-{index}.{extension}"),
            None => format!("{stem}-{index}"),
        };
        let candidate = directory.join(file_name);
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

struct RecentPopoverWidgets {
    popover: gtk::Popover,
    search: gtk::SearchEntry,
    list: gtk::ListBox,
    stack: gtk::Stack,
    open_button: gtk::Button,
}

fn build_recent_popover() -> RecentPopoverWidgets {
    let popover = gtk::Popover::new();
    popover.set_halign(gtk::Align::Start);
    popover.set_width_request(350);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    search_row.set_margin_top(6);
    search_row.set_margin_bottom(6);
    search_row.set_margin_start(6);
    search_row.set_margin_end(6);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search documents"));
    search.set_hexpand(true);
    let open_button = gtk::Button::from_icon_name("document-open-symbolic");
    open_button.set_tooltip_text(Some("Open New Document"));
    search_row.append(&search);
    search_row.append(&open_button);
    content.append(&search_row);

    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let stack = gtk::Stack::new();
    stack.set_vhomogeneous(false);
    stack.set_hhomogeneous(false);

    let empty = gtk::Box::new(gtk::Orientation::Vertical, 12);
    empty.set_halign(gtk::Align::Center);
    empty.set_valign(gtk::Align::Center);
    empty.set_margin_top(36);
    empty.set_margin_bottom(36);
    empty.set_margin_start(18);
    empty.set_margin_end(18);
    let empty_icon = gtk::Image::from_icon_name("document-open-recent-symbolic");
    empty_icon.set_pixel_size(96);
    empty_icon.add_css_class("dim-label");
    let empty_title = gtk::Label::new(Some("No Recent Documents"));
    empty_title.add_css_class("title-4");
    empty_title.add_css_class("dim-label");
    let empty_hint = gtk::Label::new(Some("Documents you open or save will appear here."));
    empty_hint.add_css_class("dim-label");
    empty_hint.set_justify(gtk::Justification::Center);
    empty_hint.set_max_width_chars(34);
    empty_hint.set_wrap(true);
    empty.append(&empty_icon);
    empty.append(&empty_title);
    empty.append(&empty_hint);
    stack.add_named(&empty, Some("empty"));

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(600);
    scrolled.set_min_content_width(300);
    scrolled.set_max_content_width(300);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_activate_on_single_click(true);
    scrolled.set_child(Some(&list));
    stack.add_named(&scrolled, Some("recent"));

    content.append(&stack);
    popover.set_child(Some(&content));

    RecentPopoverWidgets {
        popover,
        search,
        list,
        stack,
        open_button,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_save_directory_requires_an_existing_directory() {
        let mut settings = Settings::default();
        assert!(remembered_save_directory(&settings).is_none());

        settings.last_save_directory = std::env::temp_dir().to_string_lossy().to_string();
        assert_eq!(
            remembered_save_directory(&settings),
            Some(std::env::temp_dir())
        );

        settings.last_save_directory = "/sagitta/does-not-exist".to_string();
        assert!(remembered_save_directory(&settings).is_none());
    }

    #[test]
    fn folders_are_not_text_documents() {
        let root = std::env::temp_dir().join(format!(
            "sagitta-folder-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("note.txt");
        std::fs::write(&file, "text").unwrap();

        let folder_error = directory_open_error(&root).unwrap();
        assert!(folder_error.contains("is a folder"));
        assert!(folder_error.contains("choose a file"));
        assert!(directory_open_error(&file).is_none());

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_command_line_arguments_are_ignored() {
        assert!(!command_line_path_argument(""));
        assert!(command_line_path_argument("/var/home/jonathon"));
    }

    #[test]
    fn bundled_about_logo_is_the_app_icon_png() {
        assert_eq!(&ABOUT_LOGO_PNG[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(ABOUT_LOGO_PNG[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(ABOUT_LOGO_PNG[20..24].try_into().unwrap());
        assert_eq!((width, height), (256, 256));
    }

    #[test]
    fn bundled_overlays_cover_supported_theme_variants() {
        for theme in [
            "Sweet",
            "Sweet-Ambar",
            "Sweet-Ambar-Blue",
            "Sweet-Ambar-Blue-Dark",
            "Sweet-Dark",
            "Sweet-mars",
            "Space-dark",
        ] {
            assert!(bundled_theme(theme, true).is_some(), "{theme} dark");
        }
        assert!(bundled_theme("Sweet", false).is_some());
        assert!(bundled_theme("Space-dark", false).is_some());
        assert!(bundled_theme("Not-A-Theme", true).is_none());
    }

    #[test]
    fn theme_directory_overlay_prefers_requested_mode() {
        let path = std::env::temp_dir().join(format!(
            "sagitta-overlays-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let overlay_dir = path.join("themes/Sweet-Test/libadwaita");
        std::fs::create_dir_all(&overlay_dir).unwrap();
        let dark = overlay_dir.join("dark.css");
        let light = overlay_dir.join("light.css");
        std::fs::write(&dark, "/* dark */").unwrap();
        std::fs::write(&light, "/* light */").unwrap();
        let theme_dirs = vec![path.join("themes")];

        assert_eq!(
            find_theme_directory_overlay_in(&theme_dirs, "Sweet-Test", true),
            Some(dark.clone())
        );
        assert_eq!(
            find_theme_directory_overlay_in(&theme_dirs, "Sweet-Test", false),
            Some(light)
        );
        std::fs::remove_file(overlay_dir.join("light.css")).unwrap();
        assert_eq!(
            find_theme_directory_overlay_in(&theme_dirs, "Sweet-Test", false),
            Some(dark)
        );
        assert!(find_theme_directory_overlay_in(&theme_dirs, "../Sweet-Test", false).is_none());
        std::fs::remove_dir_all(path).unwrap();
    }
}
