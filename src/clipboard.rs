//! Paste file and folder paths copied from a file manager.

use gtk4 as gtk;
use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use sourceview5 as gsv;

const FILE_CLIPBOARD_MIMES: &[&str] = &[
    "text/uri-list",
    "x-special/gnome-copied-files",
    "x-special/nautilus-clipboard",
];

/// Make Ctrl+V (and the editor's Paste action) insert copied file paths instead
/// of trying to paste them as ordinary text. Plain-text paste still uses the
/// default GtkTextView handler.
pub fn install_paste_handler(
    view: &gsv::View,
    buffer: &gsv::Buffer,
    adapter: &libspelling::TextBufferAdapter,
) {
    let buffer = buffer.clone();
    let adapter = adapter.clone();
    view.connect_paste_clipboard(move |view| {
        if !view.is_editable() {
            return;
        }
        let clipboard = view.clipboard();
        let formats = clipboard.formats();
        if !clipboard_has_files(&formats) {
            return;
        }
        view.stop_signal_emission_by_name("paste-clipboard");
        paste_file_paths(clipboard, formats, buffer.clone(), adapter.clone());
    });
}

fn clipboard_has_files(formats: &gtk::gdk::ContentFormats) -> bool {
    formats.contains_type(gtk::gdk::FileList::static_type())
        || FILE_CLIPBOARD_MIMES
            .iter()
            .any(|mime| formats.contain_mime_type(mime))
}

fn paste_file_paths(
    clipboard: gtk::gdk::Clipboard,
    formats: gtk::gdk::ContentFormats,
    buffer: gsv::Buffer,
    adapter: libspelling::TextBufferAdapter,
) {
    let _ = gtk::glib::spawn_future_local(async move {
        let mut paths = uri_list_paths(&clipboard, &formats).await;
        if paths.is_empty() {
            paths = file_list_paths(&clipboard, &formats).await;
        }
        if paths.is_empty() {
            return;
        }
        let text = paths.join("\n");
        buffer.begin_user_action();
        buffer.delete_selection(true, true);
        buffer.insert_at_cursor(&text);
        buffer.end_user_action();
        adapter.invalidate_all();
    });
}

async fn uri_list_paths(
    clipboard: &gtk::gdk::Clipboard,
    formats: &gtk::gdk::ContentFormats,
) -> Vec<String> {
    let mimes: Vec<&str> = FILE_CLIPBOARD_MIMES
        .iter()
        .copied()
        .filter(|mime| formats.contain_mime_type(mime))
        .collect();
    if mimes.is_empty() {
        return Vec::new();
    }
    let Ok((stream, _mime)) = clipboard
        .read_future(&mimes, gtk::glib::Priority::DEFAULT)
        .await
    else {
        return Vec::new();
    };
    let Some(text) = read_stream_text(&stream).await else {
        return Vec::new();
    };
    parse_uri_list(&text)
}

async fn file_list_paths(
    clipboard: &gtk::gdk::Clipboard,
    formats: &gtk::gdk::ContentFormats,
) -> Vec<String> {
    if !formats.contains_type(gtk::gdk::FileList::static_type()) {
        return Vec::new();
    }
    let Ok(value) = clipboard
        .read_value_future(
            gtk::gdk::FileList::static_type(),
            gtk::glib::Priority::DEFAULT,
        )
        .await
    else {
        return Vec::new();
    };
    let Ok(files) = value.get::<gtk::gdk::FileList>() else {
        return Vec::new();
    };
    files.files().iter().map(file_path_text).collect()
}

async fn read_stream_text(stream: &gio::InputStream) -> Option<String> {
    let mut bytes = Vec::new();
    loop {
        let chunk = stream
            .read_bytes_future(64 * 1024, gtk::glib::Priority::DEFAULT)
            .await
            .ok()?;
        if chunk.as_ref().is_empty() {
            break;
        }
        bytes.extend_from_slice(chunk.as_ref());
    }
    let _ = stream.close(None::<&gio::Cancellable>);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn file_path_text(file: &gio::File) -> String {
    file.path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| file.uri().to_string())
}

fn parse_uri_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty() && !line.starts_with('#') && *line != "copy" && *line != "cut"
        })
        .map(|line| {
            let file = gio::File::for_uri(line);
            file.path()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| line.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uri_list_paths() {
        let text = "# copied items\r\nfile:///tmp/a%20b\r\nfile:///tmp/c\r\n";
        assert_eq!(parse_uri_list(text), ["/tmp/a b", "/tmp/c"]);
    }

    #[test]
    fn ignores_gnome_copy_header() {
        let text = "copy\nfile:///tmp/a\nfile:///tmp/b\n";
        assert_eq!(parse_uri_list(text), ["/tmp/a", "/tmp/b"]);
    }

    #[test]
    fn file_list_uses_local_path() {
        let file = gio::File::for_path("/tmp/example");
        assert_eq!(file_path_text(&file), "/tmp/example");
    }
}
